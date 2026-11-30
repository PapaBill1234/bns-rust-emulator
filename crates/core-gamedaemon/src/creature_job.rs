//! `CreatureJob.cpp` (lift file `creaturejob.cpp`): the job rules with a lifted body and the default stance
//! table of `CreatureJobRuleFactory`.
//!
//! LIFT: the rules call `Creature::HandleSpHeal`, `HandleSpDamage`, `HandleStance`, `HandleSp`, `SetDead` and
//! `Summoned::ApplyLevelData`. Those functions are not ported. [`CreatureJobHost`] is the seam for them. A test
//! host records each call. `ChangedProperty` is a `bool` on the seam: `true` is the `&prop` argument of the C++.

use crate::skill_result_context::SkillResult;

/// LIFT: `SKILLRESULT_HIT` (the value 1, creaturejob.cpp).
pub const SKILLRESULT_HIT: SkillResult = SkillResult(1);
/// LIFT: `SKILLRESULT_PERFECT_PARRY` (the value 5, creaturejob.cpp).
pub const SKILLRESULT_PERFECT_PARRY: SkillResult = SkillResult(5);
/// LIFT: `SKILLRESULT_CRITICAL_HIT` (the value 8, creaturejob.cpp).
pub const SKILLRESULT_CRITICAL_HIT: SkillResult = SkillResult(8);

/// LIFT: the high 16 bits of `GameObject::Id` give the object type (creaturejob.cpp).
pub fn id_type(id: u64) -> u16 {
    u16::try_from(id >> 48).unwrap_or(u16::MAX)
}

/// The creature fields that the job rules read (the `CreatureJobCreatureView` of the lift).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureJobCreature {
    /// PDB: `GameObject::Id`.
    pub id: u64,
    /// PDB: `Prop.State.x`.
    pub x: i16,
    /// PDB: `Prop.State.y`.
    pub y: i16,
    /// PDB: `Prop.State.z`.
    pub z: i16,
    /// PDB: `Prop.State.level`.
    pub level: i8,
    /// PDB: `Prop.State.stance`.
    pub stance: i8,
    /// PDB: `Prop.State._flags2` bit 0 (combat mode).
    pub combat_mode: bool,
    /// PDB: `Prop.Ability.max_sp.value`.
    pub max_sp_value: i16,
    /// PDB: `Prop.Ability.job_ability_2.value`.
    pub job_ability_2_value: i32,
    /// PDB: `Summoned::_summonedState`. `None` when the creature is not a summoned.
    pub summoned_state: Option<i32>,
}

/// PDB: `CreatureJobRule` (size 0x10). Only the `_caster` field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreatureJobRule {
    /// PDB: `CreatureJobRule::_caster`. The `GameObject::Id` of the caster. `None` is a null pointer.
    pub caster: Option<u64>,
}

/// The calls that a job rule makes on a creature. The host does each call in the order of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatureJobCall {
    /// `Creature::HandleSpHeal(0, diff, percent, prop)`.
    HandleSpHeal {
        /// The creature.
        who: u64,
        /// The second argument.
        diff: i32,
        /// The third argument.
        percent: i32,
        /// `true` when the C++ passes a `ChangedProperty*` that is not null.
        with_prop: bool,
    },
    /// `Creature::HandleSpDamage(0, diff, percent, prop)`.
    HandleSpDamage {
        /// The creature.
        who: u64,
        /// The second argument.
        diff: i32,
        /// The third argument.
        percent: i32,
        /// `true` when the C++ passes a `ChangedProperty*` that is not null.
        with_prop: bool,
    },
    /// `Creature::HandleStance(stance, nullptr, 0, prop)`.
    HandleStance {
        /// The creature.
        who: u64,
        /// The new stance.
        stance: i8,
        /// `true` when the C++ passes a `ChangedProperty*` that is not null.
        with_prop: bool,
    },
    /// `Creature::HandleSp(value, prop)`.
    HandleSp {
        /// The creature.
        who: u64,
        /// The sp value.
        value: i16,
    },
    /// `Creature::SetDead(true, prop, 0, 0, 0, true, false)`.
    SetDead {
        /// The creature.
        who: u64,
    },
    /// `Summoned::ApplyLevelData(prop, newLevel, newMasteryLevel)`.
    ApplyLevelData {
        /// The summoned.
        who: u64,
        /// The new level.
        new_level: i8,
        /// The new mastery level.
        new_mastery_level: i8,
        /// `true` when the C++ passes a `ChangedProperty*` that is not null.
        with_prop: bool,
    },
    /// `Creature::AddChangedProperty(prop)`.
    AddChangedProperty {
        /// The creature.
        who: u64,
    },
    /// `AlertSender::Write` of the "== CRASH == [creature-job-rule], invalid caster" line.
    AlertInvalidCaster,
}

/// The seam of the job rules: the creature reads and the calls of the lift that are not ported.
pub trait CreatureJobHost {
    /// The fields of a creature, or `None` when the C++ pointer is null.
    fn creature(&self, who: u64) -> Option<CreatureJobCreature>;
    /// `Pc::_summoned` of a pc.
    fn pc_summoned(&self, pc: u64) -> Option<u64>;
    /// `DuelBot::duelBotSummoned` of a duel bot.
    fn duel_bot_summoned(&self, bot: u64) -> Option<u64>;
    /// `RuleConfig::_despawnAdventSoulDistance`.
    fn despawn_advent_soul_distance(&self) -> i32;
    /// `RuleConfig::_destroyerSpRegenRuleEnable`.
    fn destroyer_sp_regen_rule_enable(&self) -> bool;
    /// Does one call.
    fn call(&mut self, call: CreatureJobCall);
}

impl CreatureJobRule {
    /// The caster view, or the crash alert of the lift (which returns `false` here).
    fn caster_or_alert(&self, host: &mut impl CreatureJobHost) -> Option<CreatureJobCreature> {
        match self.caster.and_then(|who| host.creature(who)) {
            Some(c) => Some(c),
            None => {
                tracing::error!("== CRASH == [creature-job-rule], invalid caster");
                host.call(CreatureJobCall::AlertInvalidCaster);
                None
            }
        }
    }
}

/// PDB: `BladeMasterRule::OnAttackedResultEvent` (GameDaemon 0x995c0).
///
/// Stance 2 with a perfect parry heals 1 sp and adds the changed property.
pub fn blade_master_rule_on_attacked_result_event(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    _attacker: Option<u64>,
    skill_result: SkillResult,
    _backstab: bool,
) {
    let Some(caster) = rule.caster_or_alert(host) else {
        return;
    };
    if caster.stance == 2 && skill_result == SKILLRESULT_PERFECT_PARRY {
        host.call(CreatureJobCall::HandleSpHeal {
            who: caster.id,
            diff: 1,
            percent: 0,
            with_prop: true,
        });
        host.call(CreatureJobCall::AddChangedProperty { who: caster.id });
    }
}

/// PDB: `BladeMasterRule::OnRegeneration` (GameDaemon 0x99680).
///
/// Out of combat and in stance 2 the rule heals 1 sp into the given property.
pub fn blade_master_rule_on_regeneration(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    prop: bool,
) {
    let Some(caster) = rule.caster_or_alert(host) else {
        return;
    };
    if !caster.combat_mode && caster.stance == 2 {
        host.call(CreatureJobCall::HandleSpHeal {
            who: caster.id,
            diff: 1,
            percent: 0,
            with_prop: prop,
        });
    }
}

/// PDB: `SwordMasterRule::OnAttackedResultEvent` (GameDaemon 0x997f0).
///
/// Stance 20 with a perfect parry heals 1 sp and adds the changed property.
pub fn sword_master_rule_on_attacked_result_event(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    _attacker: Option<u64>,
    skill_result: SkillResult,
    _backstab: bool,
) {
    let Some(caster) = rule.caster_or_alert(host) else {
        return;
    };
    if caster.stance == 20 && skill_result == SKILLRESULT_PERFECT_PARRY {
        host.call(CreatureJobCall::HandleSpHeal {
            who: caster.id,
            diff: 1,
            percent: 0,
            with_prop: true,
        });
        host.call(CreatureJobCall::AddChangedProperty { who: caster.id });
    }
}

/// PDB: `SwordMasterRule::OnRegeneration` (GameDaemon 0x998b0).
///
/// Out of combat and in stance 20 the rule heals 1 sp into the given property.
pub fn sword_master_rule_on_regeneration(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    prop: bool,
) {
    let Some(caster) = rule.caster_or_alert(host) else {
        return;
    };
    if !caster.combat_mode && caster.stance == 20 {
        host.call(CreatureJobCall::HandleSpHeal {
            who: caster.id,
            diff: 1,
            percent: 0,
            with_prop: prop,
        });
    }
}

/// The pc of a rule caster, when the caster is a pc (id type 1) that has a summoned.
fn pc_with_summoned(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
) -> Option<(CreatureJobCreature, u64, CreatureJobCreature)> {
    let caster = host.creature(rule.caster?)?;
    if id_type(caster.id) != 1 {
        return None;
    }
    let summoned_id = host.pc_summoned(caster.id)?;
    let summoned = host.creature(summoned_id)?;
    Some((caster, summoned_id, summoned))
}

/// PDB: `WarlockRule::OnCastSkill` (GameDaemon 0x999c0).
///
/// A pc with a summoned in state 1 or 2 that is too far from the summoned kills the summoned.
pub fn warlock_rule_on_cast_skill(rule: &CreatureJobRule, host: &mut impl CreatureJobHost) {
    let Some((caster, summoned_id, summoned)) = pc_with_summoned(rule, host) else {
        return;
    };
    if !matches!(summoned.summoned_state, Some(1 | 2)) {
        return;
    }
    let dx = i64::from(caster.x) - i64::from(summoned.x);
    let dy = i64::from(caster.y) - i64::from(summoned.y);
    let dz = i64::from(caster.z) - i64::from(summoned.z);
    let distance = host.despawn_advent_soul_distance();
    if dx * dx + dy * dy + dz * dz > i64::from(distance) * i64::from(distance) {
        host.call(CreatureJobCall::SetDead { who: summoned_id });
        host.call(CreatureJobCall::AddChangedProperty { who: summoned_id });
    }
}

/// PDB: `SummonerRule::OnLevelUp` (GameDaemon 0x99b00).
///
/// A pc with a summoned in state 1 or 2 applies the level data to the summoned and adds the changed property.
/// In the other states the level data is applied with no property.
pub fn summoner_rule_on_level_up(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    new_level: i8,
    new_mastery_level: i8,
) {
    let Some((_, summoned_id, summoned)) = pc_with_summoned(rule, host) else {
        return;
    };
    let with_prop = matches!(summoned.summoned_state, Some(1 | 2));
    host.call(CreatureJobCall::ApplyLevelData {
        who: summoned_id,
        new_level,
        new_mastery_level,
        with_prop,
    });
    if with_prop {
        host.call(CreatureJobCall::AddChangedProperty { who: summoned_id });
    }
}

/// PDB: `DestroyerRule::OnAttackedResultEvent` (GameDaemon 0x99e20).
///
/// Stance 13 with a hit or a critical hit from a creature gives 5 sp for each step of the square root of the
/// level difference (at most 2 steps). Stance 14 or 15 with a perfect parry does `job_ability_2` sp damage.
pub fn destroyer_rule_on_attacked_result_event(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    attacker: Option<u64>,
    skill_result: SkillResult,
    _backstab: bool,
) {
    let Some(caster) = rule.caster_or_alert(host) else {
        return;
    };
    let sp = if caster.stance == 13 {
        if skill_result != SKILLRESULT_HIT && skill_result != SKILLRESULT_CRITICAL_HIT {
            return;
        }
        // BUG(fixed): 0x99e20: the C++ reads `Id` of a null attacker and stops the daemon. Fix: return.
        // Client sees: same (the crash case had no output before the fault).
        let Some(attacker) = attacker.and_then(|who| host.creature(who)) else {
            return;
        };
        let attacker_type = id_type(attacker.id);
        if !matches!(attacker_type, 1 | 2 | 4 | 240 | 241) {
            return;
        }
        let level_diff = i32::from(attacker.level) - i32::from(caster.level);
        let level_diff = level_diff.max(0);
        // PARITY: `sqrt((double)levelDiff)` cut to an integer. The integer loop gives the same value.
        let mut step: i32 = 0;
        while (step + 1) * (step + 1) <= level_diff {
            step += 1;
        }
        step = step.min(2);
        Some(5 * step)
    } else {
        if !matches!(caster.stance, 14 | 15) || skill_result != SKILLRESULT_PERFECT_PARRY {
            return;
        }
        Some(caster.job_ability_2_value.wrapping_neg())
    };
    let sp = sp.unwrap_or(0);
    if sp > 0 {
        host.call(CreatureJobCall::HandleSpHeal {
            who: caster.id,
            diff: sp,
            percent: 0,
            with_prop: true,
        });
    } else if sp < 0 {
        host.call(CreatureJobCall::HandleSpDamage {
            who: caster.id,
            diff: sp,
            percent: 0,
            with_prop: true,
        });
    } else {
        return;
    }
    host.call(CreatureJobCall::AddChangedProperty { who: caster.id });
}

/// PDB: `DestroyerRule::OnRegeneration` (GameDaemon 0x99fc0).
///
/// With the rule enable flag and out of combat the rule heals 10 sp into the given property. A null caster
/// does nothing and sends no alert.
pub fn destroyer_rule_on_regeneration(rule: &CreatureJobRule, host: &mut impl CreatureJobHost, prop: bool) {
    let Some(caster) = rule.caster.and_then(|who| host.creature(who)) else {
        return;
    };
    if host.destroyer_sp_regen_rule_enable() && !caster.combat_mode {
        host.call(CreatureJobCall::HandleSpHeal {
            who: caster.id,
            diff: 10,
            percent: 0,
            with_prop: prop,
        });
    }
}

/// PDB: `SummonerRule::OnAttackResultEvent` (GameDaemon 0x9a080).
///
/// A pc (type 1) reads `Pc::_summoned`. A duel bot (type 240) reads `DuelBot::duelBotSummoned`. A summoned in
/// state 1 or 2 with stance 26 changes to stance 27.
pub fn summoner_rule_on_attack_result_event(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    _defender: Option<u64>,
    _skill_result: SkillResult,
    _consume_sp: i16,
) {
    let Some(caster) = rule.caster_or_alert(host) else {
        return;
    };
    let summoned_id = match id_type(caster.id) {
        1 => host.pc_summoned(caster.id),
        240 => host.duel_bot_summoned(caster.id),
        _ => None,
    };
    let Some(summoned) = summoned_id.and_then(|who| host.creature(who)) else {
        return;
    };
    let summoned_id = summoned.id;
    let Some(summoned) = host.creature(summoned_id) else {
        return;
    };
    if matches!(summoned.summoned_state, Some(1 | 2)) && summoned.stance == 26 {
        host.call(CreatureJobCall::HandleStance {
            who: summoned_id,
            stance: 27,
            with_prop: true,
        });
        host.call(CreatureJobCall::AddChangedProperty { who: summoned_id });
    }
}

/// PDB: `SummonerRule::OnCombatModeChanged` (GameDaemon 0x9a1f0).
///
/// A pc with a summoned in state 1 or 2 and stance 27 changes the summoned to stance 0 when the combat mode
/// goes off.
pub fn summoner_rule_on_combat_mode_changed(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    combat_mode: bool,
    _prop: bool,
) {
    let Some((_, summoned_id, summoned)) = pc_with_summoned(rule, host) else {
        return;
    };
    if matches!(summoned.summoned_state, Some(1 | 2)) && !combat_mode && summoned.stance == 27 {
        host.call(CreatureJobCall::HandleStance {
            who: summoned_id,
            stance: 0,
            with_prop: true,
        });
        host.call(CreatureJobCall::AddChangedProperty { who: summoned_id });
    }
}

/// PDB: `AssassinRule::OnAttackedResultEvent` (GameDaemon 0x9a300).
///
/// Stance 18 with a hit or a critical hit changes the stance to 0.
pub fn assassin_rule_on_attacked_result_event(
    rule: &CreatureJobRule,
    host: &mut impl CreatureJobHost,
    _attacker: Option<u64>,
    skill_result: SkillResult,
    _backstab: bool,
) {
    let Some(caster) = rule.caster_or_alert(host) else {
        return;
    };
    if caster.stance == 18 && (skill_result == SKILLRESULT_HIT || skill_result == SKILLRESULT_CRITICAL_HIT) {
        host.call(CreatureJobCall::HandleStance {
            who: caster.id,
            stance: 0,
            with_prop: true,
        });
        host.call(CreatureJobCall::AddChangedProperty { who: caster.id });
    }
}

/// PDB: `ArcherRule::OnRegeneration` (GameDaemon 0x9a5d0).
///
/// Out of combat the rule heals 1 sp into the given property.
pub fn archer_rule_on_regeneration(rule: &CreatureJobRule, host: &mut impl CreatureJobHost, prop: bool) {
    let Some(caster) = rule.caster.and_then(|who| host.creature(who)) else {
        return;
    };
    if !caster.combat_mode {
        host.call(CreatureJobCall::HandleSpHeal {
            who: caster.id,
            diff: 1,
            percent: 0,
            with_prop: prop,
        });
    }
}

/// PDB: `ArcherRule::OnEnterWorld` (GameDaemon 0x9a640).
///
/// Sets the sp to `max_sp` through the given property.
pub fn archer_rule_on_enter_world(rule: &CreatureJobRule, host: &mut impl CreatureJobHost, prop: bool) {
    let Some(caster) = rule.caster.and_then(|who| host.creature(who)) else {
        return;
    };
    if !prop {
        return;
    }
    host.call(CreatureJobCall::HandleSp {
        who: caster.id,
        value: caster.max_sp_value,
    });
}

/// PDB: `CreatureJobRuleFactory::GetDefaultStance` (GameDaemon 0x9ac60).
///
/// The default stance of a job. A job that is not in the table gives 0.
pub fn creature_job_rule_factory_get_default_stance(job: i8) -> i8 {
    match job {
        1 => 2,
        2 => 4,
        3 => 8,
        4 => 11,
        5 => 13,
        6 => 16,
        7 => 17,
        8 => 20,
        9 => 28,
        10 => 30,
        11 => 32,
        12 => 34,
        16..=19 => 26,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A test host: a map of creatures, two rule flags and the list of the calls.
    #[derive(Default)]
    struct Recorder {
        creatures: HashMap<u64, CreatureJobCreature>,
        pc_summoned: HashMap<u64, u64>,
        duel_bot_summoned: HashMap<u64, u64>,
        despawn_advent_soul_distance: i32,
        destroyer_sp_regen_rule_enable: bool,
        calls: Vec<CreatureJobCall>,
    }

    impl CreatureJobHost for Recorder {
        fn creature(&self, who: u64) -> Option<CreatureJobCreature> {
            self.creatures.get(&who).copied()
        }
        fn pc_summoned(&self, pc: u64) -> Option<u64> {
            self.pc_summoned.get(&pc).copied()
        }
        fn duel_bot_summoned(&self, bot: u64) -> Option<u64> {
            self.duel_bot_summoned.get(&bot).copied()
        }
        fn despawn_advent_soul_distance(&self) -> i32 {
            self.despawn_advent_soul_distance
        }
        fn destroyer_sp_regen_rule_enable(&self) -> bool {
            self.destroyer_sp_regen_rule_enable
        }
        fn call(&mut self, call: CreatureJobCall) {
            self.calls.push(call);
        }
    }

    const PC: u64 = 1 << 48 | 7;
    const SUMMONED: u64 = 2 << 48 | 9;
    const BOT: u64 = 240 << 48 | 3;

    fn creature(id: u64) -> CreatureJobCreature {
        CreatureJobCreature {
            id,
            stance: 1,
            ..Default::default()
        }
    }

    fn with(who: u64) -> CreatureJobRule {
        CreatureJobRule { caster: Some(who) }
    }

    fn sp_heal(who: u64, diff: i32, with_prop: bool) -> CreatureJobCall {
        CreatureJobCall::HandleSpHeal {
            who,
            diff,
            percent: 0,
            with_prop,
        }
    }

    fn stance(who: u64, value: i8) -> [CreatureJobCall; 2] {
        [
            CreatureJobCall::HandleStance {
                who,
                stance: value,
                with_prop: true,
            },
            CreatureJobCall::AddChangedProperty { who },
        ]
    }

    /// The parry tests that the three "stance + perfect parry" rules share.
    #[test]
    fn parry_rules() {
        for (run, want_stance) in [
            (
                blade_master_rule_on_attacked_result_event as fn(&_, &mut Recorder, _, _, _),
                2i8,
            ),
            (sword_master_rule_on_attacked_result_event, 20),
        ] {
            for (caster_stance, result, want) in [
                (
                    want_stance,
                    SKILLRESULT_PERFECT_PARRY,
                    vec![
                        sp_heal(PC, 1, true),
                        CreatureJobCall::AddChangedProperty { who: PC },
                    ],
                ),
                (want_stance, SKILLRESULT_HIT, vec![]),
                (want_stance + 1, SKILLRESULT_PERFECT_PARRY, vec![]),
                (want_stance, SkillResult(0), vec![]),
            ] {
                let mut r = Recorder::default();
                r.creatures.insert(
                    PC,
                    CreatureJobCreature {
                        stance: caster_stance,
                        ..creature(PC)
                    },
                );
                run(&with(PC), &mut r, Some(BOT), result, false);
                assert_eq!(r.calls, want, "stance {caster_stance} result {result:?}");
            }
            let mut r = Recorder::default();
            run(
                &CreatureJobRule::default(),
                &mut r,
                None,
                SKILLRESULT_PERFECT_PARRY,
                false,
            );
            assert_eq!(r.calls, [CreatureJobCall::AlertInvalidCaster]);
        }
    }

    /// The regeneration tests of BladeMaster, SwordMaster, Destroyer and Archer.
    #[test]
    fn on_regeneration_rules() {
        type Run = fn(&CreatureJobRule, &mut Recorder, bool);
        for (run, want_stance, diff) in [
            (blade_master_rule_on_regeneration as Run, Some(2i8), 1),
            (sword_master_rule_on_regeneration, Some(20), 1),
            (destroyer_rule_on_regeneration, None, 10),
            (archer_rule_on_regeneration, None, 1),
        ] {
            let stance_ok = want_stance.unwrap_or(1);
            let mut r = Recorder {
                destroyer_sp_regen_rule_enable: true,
                ..Default::default()
            };
            r.creatures.insert(
                PC,
                CreatureJobCreature {
                    stance: stance_ok,
                    ..creature(PC)
                },
            );
            run(&with(PC), &mut r, true);
            assert_eq!(r.calls, [sp_heal(PC, diff, true)]);
            // Combat mode stops the rule.
            let mut r = Recorder {
                destroyer_sp_regen_rule_enable: true,
                ..Default::default()
            };
            r.creatures.insert(
                PC,
                CreatureJobCreature {
                    stance: stance_ok,
                    combat_mode: true,
                    ..creature(PC)
                },
            );
            run(&with(PC), &mut r, false);
            assert_eq!(r.calls, []);
            // A null caster: BladeMaster and SwordMaster alert, the other two do nothing.
            let mut r = Recorder::default();
            run(&CreatureJobRule::default(), &mut r, false);
            let alert = want_stance.is_some();
            assert_eq!(
                r.calls,
                if alert {
                    vec![CreatureJobCall::AlertInvalidCaster]
                } else {
                    vec![]
                }
            );
        }
        // Stance is a condition for BladeMaster and SwordMaster only.
        let mut r = Recorder::default();
        r.creatures.insert(PC, creature(PC));
        blade_master_rule_on_regeneration(&with(PC), &mut r, false);
        assert_eq!(r.calls, []);
        let mut r = Recorder::default();
        destroyer_rule_on_regeneration(&with(PC), &mut r, false);
        assert_eq!(r.calls, []);
        // The rule flag is off.
        let mut r = Recorder::default();
        r.creatures.insert(PC, creature(PC));
        destroyer_rule_on_regeneration(&with(PC), &mut r, false);
        assert_eq!(r.calls, []);
    }

    #[test]
    fn destroyer_rule_on_attacked_result_event_stance_13() {
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                stance: 13,
                level: 10,
                ..creature(PC)
            },
        );
        r.creatures.insert(
            BOT,
            CreatureJobCreature {
                level: 19,
                ..creature(BOT)
            },
        );
        destroyer_rule_on_attacked_result_event(&with(PC), &mut r, Some(BOT), SKILLRESULT_HIT, false);
        assert_eq!(
            r.calls,
            [
                sp_heal(PC, 10, true),
                CreatureJobCall::AddChangedProperty { who: PC }
            ]
        );
        // The step is at most 2.
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                stance: 13,
                level: 1,
                ..creature(PC)
            },
        );
        r.creatures.insert(
            BOT,
            CreatureJobCreature {
                level: 50,
                ..creature(BOT)
            },
        );
        destroyer_rule_on_attacked_result_event(
            &with(PC),
            &mut r,
            Some(BOT),
            SKILLRESULT_CRITICAL_HIT,
            false,
        );
        assert_eq!(
            r.calls,
            [
                sp_heal(PC, 10, true),
                CreatureJobCall::AddChangedProperty { who: PC }
            ]
        );
        // A negative level difference is 0, thus no call.
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                stance: 13,
                level: 20,
                ..creature(PC)
            },
        );
        r.creatures.insert(
            BOT,
            CreatureJobCreature {
                level: 19,
                ..creature(BOT)
            },
        );
        destroyer_rule_on_attacked_result_event(&with(PC), &mut r, Some(BOT), SKILLRESULT_HIT, false);
        assert_eq!(r.calls, []);
    }

    #[test]
    fn destroyer_rule_on_attacked_result_event_attacker_type() {
        for (ty, want) in [
            (1u16, true),
            (2, true),
            (4, true),
            (240, true),
            (241, true),
            (3, false),
            (0, false),
        ] {
            let mut r = Recorder::default();
            r.creatures.insert(
                PC,
                CreatureJobCreature {
                    stance: 13,
                    ..creature(PC)
                },
            );
            let attacker = u64::from(ty) << 48 | 1;
            r.creatures.insert(
                attacker,
                CreatureJobCreature {
                    level: 9,
                    ..creature(attacker)
                },
            );
            destroyer_rule_on_attacked_result_event(
                &with(PC),
                &mut r,
                Some(attacker),
                SKILLRESULT_HIT,
                false,
            );
            assert_eq!(!r.calls.is_empty(), want, "type {ty}");
        }
        // A result that is not a hit does nothing.
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                stance: 13,
                ..creature(PC)
            },
        );
        r.creatures.insert(BOT, creature(BOT));
        destroyer_rule_on_attacked_result_event(
            &with(PC),
            &mut r,
            Some(BOT),
            SKILLRESULT_PERFECT_PARRY,
            false,
        );
        assert_eq!(r.calls, []);
        // A null attacker (the C++ crash).
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                stance: 13,
                ..creature(PC)
            },
        );
        destroyer_rule_on_attacked_result_event(&with(PC), &mut r, None, SKILLRESULT_HIT, false);
        assert_eq!(r.calls, []);
    }

    #[test]
    fn destroyer_rule_on_attacked_result_event_parry() {
        for stance_value in [14i8, 15] {
            let mut r = Recorder::default();
            r.creatures.insert(
                PC,
                CreatureJobCreature {
                    stance: stance_value,
                    job_ability_2_value: 30,
                    ..creature(PC)
                },
            );
            destroyer_rule_on_attacked_result_event(
                &with(PC),
                &mut r,
                Some(BOT),
                SKILLRESULT_PERFECT_PARRY,
                false,
            );
            assert_eq!(
                r.calls,
                [
                    CreatureJobCall::HandleSpDamage {
                        who: PC,
                        diff: -30,
                        percent: 0,
                        with_prop: true
                    },
                    CreatureJobCall::AddChangedProperty { who: PC }
                ]
            );
        }
        // job_ability_2 == 0 gives no call (sp == 0).
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                stance: 14,
                ..creature(PC)
            },
        );
        destroyer_rule_on_attacked_result_event(
            &with(PC),
            &mut r,
            Some(BOT),
            SKILLRESULT_PERFECT_PARRY,
            false,
        );
        assert_eq!(r.calls, []);
        // Other stance or result.
        for (stance_value, result) in [(13i8, SKILLRESULT_PERFECT_PARRY), (14, SKILLRESULT_HIT)] {
            let mut r = Recorder::default();
            r.creatures.insert(
                PC,
                CreatureJobCreature {
                    stance: stance_value,
                    ..creature(PC)
                },
            );
            destroyer_rule_on_attacked_result_event(&with(PC), &mut r, Some(BOT), result, false);
            assert_eq!(r.calls, []);
        }
        let mut r = Recorder::default();
        destroyer_rule_on_attacked_result_event(
            &CreatureJobRule::default(),
            &mut r,
            None,
            SKILLRESULT_HIT,
            false,
        );
        assert_eq!(r.calls, [CreatureJobCall::AlertInvalidCaster]);
    }

    fn with_summoned(state: i32, summoned_stance: i8) -> Recorder {
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                x: 100,
                y: 200,
                z: 300,
                ..creature(PC)
            },
        );
        r.pc_summoned.insert(PC, SUMMONED);
        r.creatures.insert(
            SUMMONED,
            CreatureJobCreature {
                stance: summoned_stance,
                summoned_state: Some(state),
                ..creature(SUMMONED)
            },
        );
        r
    }

    #[test]
    fn warlock_rule_on_cast_skill() {
        let mut r = with_summoned(1, 1);
        r.despawn_advent_soul_distance = 10;
        r.creatures.get_mut(&SUMMONED).unwrap().x = 105;
        super::warlock_rule_on_cast_skill(&with(PC), &mut r);
        assert_eq!(
            r.calls,
            [
                CreatureJobCall::SetDead { who: SUMMONED },
                CreatureJobCall::AddChangedProperty { who: SUMMONED }
            ]
        );
        // In range (dx 5, dy 0, dz 0: 25 <= 100).
        let mut r = with_summoned(2, 1);
        r.despawn_advent_soul_distance = 10;
        r.creatures.get_mut(&SUMMONED).unwrap().x = 105;
        r.creatures.get_mut(&SUMMONED).unwrap().y = 200;
        r.creatures.get_mut(&SUMMONED).unwrap().z = 300;
        super::warlock_rule_on_cast_skill(&with(PC), &mut r);
        assert_eq!(r.calls, []);
        // State 0.
        let mut r = with_summoned(0, 1);
        super::warlock_rule_on_cast_skill(&with(PC), &mut r);
        assert_eq!(r.calls, []);
        // Not a pc.
        let mut r = with_summoned(1, 1);
        super::warlock_rule_on_cast_skill(&with(BOT), &mut r);
        assert_eq!(r.calls, []);
        // No summoned.
        let mut r = with_summoned(1, 1);
        r.pc_summoned.clear();
        super::warlock_rule_on_cast_skill(&with(PC), &mut r);
        assert_eq!(r.calls, []);
        // Null caster.
        let mut r = with_summoned(1, 1);
        super::warlock_rule_on_cast_skill(&CreatureJobRule::default(), &mut r);
        assert_eq!(r.calls, []);
    }

    #[test]
    fn summoner_rule_on_level_up() {
        for state in [1, 2] {
            let mut r = with_summoned(state, 1);
            super::summoner_rule_on_level_up(&with(PC), &mut r, 20, 5);
            assert_eq!(
                r.calls,
                [
                    CreatureJobCall::ApplyLevelData {
                        who: SUMMONED,
                        new_level: 20,
                        new_mastery_level: 5,
                        with_prop: true
                    },
                    CreatureJobCall::AddChangedProperty { who: SUMMONED }
                ]
            );
        }
        let mut r = with_summoned(0, 1);
        super::summoner_rule_on_level_up(&with(PC), &mut r, 20, 5);
        assert_eq!(
            r.calls,
            [CreatureJobCall::ApplyLevelData {
                who: SUMMONED,
                new_level: 20,
                new_mastery_level: 5,
                with_prop: false
            }]
        );
        let mut r = with_summoned(1, 1);
        super::summoner_rule_on_level_up(&CreatureJobRule::default(), &mut r, 20, 5);
        assert_eq!(r.calls, []);
    }

    #[test]
    fn summoner_rule_on_attack_result_event() {
        let mut r = with_summoned(1, 26);
        super::summoner_rule_on_attack_result_event(&with(PC), &mut r, None, SKILLRESULT_HIT, 0);
        assert_eq!(r.calls, stance(SUMMONED, 27));
        for (state, summoned_stance) in [(0, 26), (3, 26), (1, 25), (2, 27)] {
            let mut r = with_summoned(state, summoned_stance);
            super::summoner_rule_on_attack_result_event(&with(PC), &mut r, None, SKILLRESULT_HIT, 0);
            assert_eq!(r.calls, [], "state {state} stance {summoned_stance}");
        }
        // Other id types do nothing.
        let mut r = with_summoned(1, 26);
        super::summoner_rule_on_attack_result_event(&with(SUMMONED), &mut r, None, SKILLRESULT_HIT, 0);
        assert_eq!(r.calls, []);
        // A duel bot reads its own summoned.
        let mut r = with_summoned(2, 26);
        r.creatures.insert(BOT, creature(BOT));
        r.duel_bot_summoned.insert(BOT, SUMMONED);
        super::summoner_rule_on_attack_result_event(&with(BOT), &mut r, None, SKILLRESULT_HIT, 0);
        assert_eq!(r.calls, stance(SUMMONED, 27));
    }

    #[test]
    fn summoner_rule_on_attack_result_event_no_summoned_and_alert() {
        let mut r = with_summoned(2, 26);
        r.creatures.insert(BOT, creature(BOT));
        super::summoner_rule_on_attack_result_event(&with(BOT), &mut r, None, SKILLRESULT_HIT, 0);
        assert_eq!(r.calls, []);
        let mut r = with_summoned(2, 26);
        r.pc_summoned.clear();
        super::summoner_rule_on_attack_result_event(&with(PC), &mut r, None, SKILLRESULT_HIT, 0);
        assert_eq!(r.calls, []);
        let mut r = Recorder::default();
        super::summoner_rule_on_attack_result_event(
            &CreatureJobRule::default(),
            &mut r,
            None,
            SKILLRESULT_HIT,
            0,
        );
        assert_eq!(r.calls, [CreatureJobCall::AlertInvalidCaster]);
    }

    #[test]
    fn summoner_rule_on_combat_mode_changed() {
        let mut r = with_summoned(1, 27);
        super::summoner_rule_on_combat_mode_changed(&with(PC), &mut r, false, true);
        assert_eq!(r.calls, stance(SUMMONED, 0));
        for (state, summoned_stance, combat) in [(1, 27, true), (0, 27, false), (2, 26, false)] {
            let mut r = with_summoned(state, summoned_stance);
            super::summoner_rule_on_combat_mode_changed(&with(PC), &mut r, combat, true);
            assert_eq!(r.calls, []);
        }
        // Not a pc.
        let mut r = with_summoned(1, 27);
        super::summoner_rule_on_combat_mode_changed(&with(SUMMONED), &mut r, false, true);
        assert_eq!(r.calls, []);
    }

    #[test]
    fn assassin_rule_on_attacked_result_event() {
        for result in [SKILLRESULT_HIT, SKILLRESULT_CRITICAL_HIT] {
            let mut r = Recorder::default();
            r.creatures.insert(
                PC,
                CreatureJobCreature {
                    stance: 18,
                    ..creature(PC)
                },
            );
            super::assassin_rule_on_attacked_result_event(&with(PC), &mut r, None, result, false);
            assert_eq!(r.calls, stance(PC, 0));
        }
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                stance: 18,
                ..creature(PC)
            },
        );
        super::assassin_rule_on_attacked_result_event(
            &with(PC),
            &mut r,
            None,
            SKILLRESULT_PERFECT_PARRY,
            false,
        );
        assert_eq!(r.calls, []);
        let mut r = Recorder::default();
        r.creatures.insert(PC, creature(PC));
        super::assassin_rule_on_attacked_result_event(&with(PC), &mut r, None, SKILLRESULT_HIT, false);
        assert_eq!(r.calls, []);
        let mut r = Recorder::default();
        super::assassin_rule_on_attacked_result_event(
            &CreatureJobRule::default(),
            &mut r,
            None,
            SKILLRESULT_HIT,
            false,
        );
        assert_eq!(r.calls, [CreatureJobCall::AlertInvalidCaster]);
    }

    #[test]
    fn archer_rule_on_enter_world() {
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                max_sp_value: 120,
                ..creature(PC)
            },
        );
        super::archer_rule_on_enter_world(&with(PC), &mut r, true);
        assert_eq!(r.calls, [CreatureJobCall::HandleSp { who: PC, value: 120 }]);
        // Null property.
        let mut r = Recorder::default();
        r.creatures.insert(
            PC,
            CreatureJobCreature {
                max_sp_value: 120,
                ..creature(PC)
            },
        );
        super::archer_rule_on_enter_world(&with(PC), &mut r, false);
        assert_eq!(r.calls, []);
        // Null caster.
        let mut r = Recorder::default();
        super::archer_rule_on_enter_world(&CreatureJobRule::default(), &mut r, true);
        assert_eq!(r.calls, []);
    }

    #[test]
    fn creature_job_rule_factory_get_default_stance_table() {
        let want: Vec<i8> = (0i8..=20)
            .map(creature_job_rule_factory_get_default_stance)
            .collect();
        assert_eq!(
            want,
            [
                0, 2, 4, 8, 11, 13, 16, 17, 20, 28, 30, 32, 34, 0, 0, 0, 26, 26, 26, 26, 0
            ]
        );
        assert_eq!(creature_job_rule_factory_get_default_stance(-1), 0);
        assert_eq!(creature_job_rule_factory_get_default_stance(127), 0);
    }
}
