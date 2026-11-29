//! `Guild.cpp`, `GuildCraft.cpp`, `GuildUniform.cpp`, `GuildJoinTicket.cpp` and `Contribution.cpp`: small guild
//! functions.

use crate::contribution::NpcContribution;

/// LIFT: the local time seam of `_localtime64_s` and `_mktime64`. The core has no clock and no time zone.
pub trait LocalTimeOps {
    /// The time of `now`'s local day with the hour, the minute and the second set (`_localtime64_s`, then
    /// `_mktime64`). `None` is a `_localtime64_s` failure.
    fn local_day_time(&self, now: i64, hour: i32, min: i32, sec: i32) -> Option<i64>;
}

/// LIFT: the number of entries of `Guild::_guildMember` and `Guild::_waitingGuildMember` (PDB `[100]`).
// ❓ PDB constant name of the member array size not looked up.
pub const GUILD_MEMBER_MAX: usize = 100;

/// PDB: `Guild` (only the member ids and counts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuildMembers {
    /// PDB: `Guild::Member::pcDbId` of `Guild::_guildMember`.
    pub guild_member: [u64; GUILD_MEMBER_MAX],
    /// PDB: `Guild::_guildMemberCount`.
    pub guild_member_count: i32,
    /// PDB: `Guild::WaitingMember::pcDbId` of `Guild::_waitingGuildMember`.
    pub waiting_guild_member: [u64; GUILD_MEMBER_MAX],
    /// PDB: `Guild::_waitingGuildMemberCount`.
    pub waiting_guild_member_count: i32,
    /// PDB: `Guild::Member::name` of `Guild::_guildMember`.
    // LIFT: a short `Vec` stands for empty names at the end.
    pub guild_member_name: Vec<Vec<u16>>,
}

impl Default for GuildMembers {
    fn default() -> Self {
        Self {
            guild_member: [0; GUILD_MEMBER_MAX],
            guild_member_count: 0,
            waiting_guild_member: [0; GUILD_MEMBER_MAX],
            waiting_guild_member_count: 0,
            guild_member_name: Vec::new(),
        }
    }
}

/// LIFT: the shared loop of `findByPcDbId` and `findByPcDbIdInWaiting`. The loop reads all 100 entries.
fn find_member(list: &[u64; GUILD_MEMBER_MAX], count: i32, pc_db_id: u64) -> i32 {
    if count <= 0 {
        return -1;
    }
    list.iter()
        .position(|&id| id == pc_db_id)
        .and_then(|i| i32::try_from(i).ok())
        .unwrap_or(-1)
}

impl GuildMembers {
    /// PDB: `Guild::findByPcName` (GameDaemon 0xfa770).
    ///
    /// The index of the first of the 100 members with the name (`_wcsicmp`), or -1. A count of 0 or less
    /// gives -1.
    pub fn find_by_pc_name(&self, pc_name: &[u16]) -> i32 {
        if self.guild_member_count <= 0 {
            return -1;
        }
        (0..GUILD_MEMBER_MAX)
            .position(|i| {
                let name = self.guild_member_name.get(i).map_or(&[][..], Vec::as_slice);
                crate::wide::wcsicmp(name, pc_name) == 0
            })
            .and_then(|i| i32::try_from(i).ok())
            .unwrap_or(-1)
    }

    /// PDB: `Guild::findByPcDbId` (GameDaemon 0xfa740). The index, or -1.
    pub fn find_by_pc_db_id(&self, pc_db_id: u64) -> i32 {
        find_member(&self.guild_member, self.guild_member_count, pc_db_id)
    }

    /// PDB: `Guild::findByPcDbIdInWaiting` (GameDaemon 0xfa7f0). The index, or -1.
    pub fn find_by_pc_db_id_in_waiting(&self, pc_db_id: u64) -> i32 {
        find_member(
            &self.waiting_guild_member,
            self.waiting_guild_member_count,
            pc_db_id,
        )
    }
}

/// PDB: `Guild::GetBanishOpenGuildMemberCountResetTime` (GameDaemon 0xe5fd0).
///
/// Today's reset time at `reset_hour`. Before that time, the reset time of yesterday. A local time failure
/// gives 0.
// LIFT: the body does not read `this`. The port is a free function.
pub fn guild_get_banish_open_guild_member_count_reset_time(
    clock: &impl LocalTimeOps,
    now: i64,
    reset_hour: i32,
) -> i64 {
    let Some(mut reset_time) = clock.local_day_time(now, reset_hour, 0, 0) else {
        return 0;
    };
    if now < reset_time {
        reset_time -= 86_400;
    }
    reset_time
}

/// PDB: `GuildContribution::GuildContributionInfo`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildContributionInfo {
    /// PDB: `GuildContribution::GuildContributionInfo::guildId`.
    pub guild_id: u64,
    /// PDB: `GuildContribution::GuildContributionInfo::attackOrder`.
    pub attack_order: i16,
    /// PDB: `GuildContribution::GuildContributionInfo::damage`.
    pub damage: [i64; 2],
}

/// PDB: `GuildContribution`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildContribution {
    /// PDB base `NpcContribution`.
    pub base: NpcContribution,
    /// PDB: `GuildContribution::_contributionList`.
    pub contribution_list: [GuildContributionInfo; 5],
    /// PDB: `GuildContribution::_contributionListCount`.
    pub contribution_list_count: i8,
    /// PDB: `GuildContribution::_attackOrder`.
    pub attack_order: i16,
}

impl GuildContribution {
    /// PDB: `GuildContribution::TopContributionGroupId` (GameDaemon 0x994e0).
    ///
    /// The guild id of the first list entry, or 0 when the list is empty.
    pub fn top_contribution_group_id(&self) -> i64 {
        if self.contribution_list_count <= 0 {
            return 0;
        }
        // PARITY: the C++ gives the unsigned guild id as `__int64`.
        self.contribution_list[0].guild_id.cast_signed()
    }

    /// PDB: `GuildContribution::TotalDamage` (GameDaemon 0x99500).
    ///
    /// The damage entry 1 of the first list entry, or 0 when the list is empty.
    pub fn total_damage(&self) -> i64 {
        if self.contribution_list_count <= 0 {
            return 0;
        }
        self.contribution_list[0].damage[1]
    }

    /// PDB: `GuildContribution::Reset` (GameDaemon 0x99520).
    pub fn reset(&mut self) {
        self.base.total_damage = 0;
        self.attack_order = 0;
        self.contribution_list = [GuildContributionInfo::default(); 5];
        self.contribution_list_count = 0;
    }
}

/// PDB: `FactionContribution`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FactionContribution {
    /// PDB base `NpcContribution`.
    pub base: NpcContribution,
    /// PDB: `FactionContribution::_firstAttackFaction`.
    pub first_attack_faction: i8,
    /// PDB: `FactionContribution::_mainFaction1Damage`.
    pub main_faction1_damage: [i64; 2],
    /// PDB: `FactionContribution::_mainFaction2Damage`.
    pub main_faction2_damage: [i64; 2],
}

impl FactionContribution {
    /// PDB: `FactionContribution::Reset` (GameDaemon 0x98e40).
    pub fn reset(&mut self) {
        self.base.total_damage = 0;
        self.first_attack_faction = 0;
        self.main_faction1_damage = [0; 2];
        self.main_faction2_damage = [0; 2];
    }

    /// PDB: `FactionContribution::TotalDamage` (GameDaemon 0x98e00).
    ///
    /// The damage entry 1 of the top faction (1 or 2). Another top faction gives 0.
    pub fn total_damage(&self) -> i64 {
        match self.top_contribution_group_id() {
            1 => self.main_faction1_damage[1],
            2 => self.main_faction2_damage[1],
            _ => 0,
        }
    }

    /// PDB: `FactionContribution::TopContributionGroupId` (GameDaemon 0x98dd0).
    ///
    /// The faction with more damage (entry 0). A tie gives the first attack faction.
    pub fn top_contribution_group_id(&self) -> i64 {
        let v1 = self.main_faction1_damage[0];
        let v2 = self.main_faction2_damage[0];
        match v1.cmp(&v2) {
            core::cmp::Ordering::Greater => 1,
            core::cmp::Ordering::Less => 2,
            core::cmp::Ordering::Equal => i64::from(self.first_attack_faction),
        }
    }
}

/// PDB: `GuildCraft::Assentient` (the fields that the ported functions read).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildCraftAssentient {
    /// PDB: `GuildCraft::Assentient::productionType`.
    pub production_type: i8,
    /// PDB: `GuildCraft::Assentient::quota`.
    pub quota: i8,
}

/// PDB: `GuildCraft` (the fields that the ported functions use).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildCraft {
    /// PDB: `GuildCraft::_state`.
    // ❓ PDB enumerator names of the craft state are not looked up (1 donation, 2 donated, 3 making).
    pub state: i8,
    /// PDB: `GuildCraft::_productDataId`.
    pub product_data_id: i32,
    /// PDB: `GuildCraft::_productLevel`.
    pub product_level: i16,
    /// PDB: `GuildCraft::_productTotalAmount`.
    pub product_total_amount: i32,
    /// PDB: `GuildCraft::_productRemainAmount`.
    pub product_remain_amount: i32,
    /// PDB: `GuildCraft::_startTime`.
    pub start_time: i64,
    /// PDB: `GuildCraft::_endTime`.
    pub end_time: i64,
    /// PDB: `GuildCraft::_assentients`.
    pub assentients: [GuildCraftAssentient; 7],
    /// PDB: `GuildCraft::_normalMaterialsCount`.
    pub normal_materials_count: i8,
    /// PDB: `GuildCraft::_brandMaterialsCount`.
    pub brand_materials_count: i8,
    /// PDB: `GuildCraft::_assentientsCount`.
    pub assentients_count: i8,
    /// PDB: `GuildCraft::_assentientsCompletedCount`.
    pub assentients_completed_count: i8,
    /// PDB: `GuildCraft::_normalMaterialsCompletedCount`.
    pub normal_materials_completed_count: i8,
    /// PDB: `GuildCraft::_brandMaterialsCompletedCount`.
    pub brand_materials_completed_count: i8,
}

impl GuildCraft {
    /// PDB: `GuildCraft::EnableDonationGuildCraft` (GameDaemon 0x114c30).
    pub fn enable_donation_guild_craft(&self) -> bool {
        self.state == 1
    }

    /// PDB: `GuildCraft::GetAsseintGuildCraftQuota` (GameDaemon 0x114960).
    ///
    /// The quota of the first assentient with the production type, else 0.
    pub fn get_asseint_guild_craft_quota(&self, production_type: i8) -> i8 {
        self.assentients
            .iter()
            .find(|a| a.production_type == production_type)
            .map_or(0, |a| a.quota)
    }

    /// PDB: `GuildCraft::IsCompletedGuildCraftDonation` (GameDaemon 0x115190).
    ///
    /// All three counts are complete: set the state to 2 and give true.
    pub fn is_completed_guild_craft_donation(&mut self) -> bool {
        if self.assentients_count == self.assentients_completed_count
            && self.normal_materials_count == self.normal_materials_completed_count
            && self.brand_materials_count == self.brand_materials_completed_count
        {
            self.state = 2;
            return true;
        }
        false
    }

    /// PDB: `GuildCraft::MakeGuildCraft` (GameDaemon 0x114b90).
    pub fn make_guild_craft(
        &mut self,
        product_data_id: i32,
        product_level: i16,
        product_total_amount: i32,
        start_time: i64,
        end_time: i64,
    ) {
        self.state = 3;
        self.start_time = start_time;
        self.product_data_id = product_data_id;
        self.product_level = product_level;
        self.product_total_amount = product_total_amount;
        self.product_remain_amount = product_total_amount;
        self.end_time = end_time;
    }
}

/// PDB: `GuildJoinTicket`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildJoinTicket {
    /// PDB: `GuildJoinTicket::_pcdbid`.
    pub pcdbid: u64,
    /// PDB: `GuildJoinTicket::_guildId`.
    pub guild_id: u64,
    /// PDB: `GuildJoinTicket::_ticketType`.
    pub ticket_type: i16,
    /// PDB: `GuildJoinTicket::_ticketState`.
    pub ticket_state: i16,
    /// PDB: `GuildJoinTicket::_expirationTime`.
    pub expiration_time: i64,
    /// PDB: `GuildJoinTicket::_ticketListPerGuild`. False is a null pointer.
    pub has_ticket_list_per_guild: bool,
}

impl GuildJoinTicket {
    /// PDB: `GuildJoinTicket::GuildJoinTicket` (GameDaemon 0x115dc0). All fields are 0.
    pub fn new() -> Self {
        Self::default()
    }
}

/// PDB: `GuildJoinTicketListPerGuild`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuildJoinTicketListPerGuild {
    /// PDB: `GuildJoinTicketListPerGuild::_guildId`.
    pub guild_id: u64,
    /// PDB: `GuildJoinTicketListPerGuild::_ticketList`. `None` is a null pointer.
    // LIFT: the port keeps the ticket key (the pc db id) in place of the pointer.
    pub ticket_list: [Option<u64>; 50],
    /// PDB: `GuildJoinTicketListPerGuild::_guildApplicationCount`.
    pub guild_application_count: i32,
    /// PDB: `GuildJoinTicketListPerGuild::_guildInvitationCount`.
    pub guild_invitation_count: i32,
    /// PDB: `GuildJoinTicketListPerGuild::_maxGuildApplicationQuota`.
    pub max_guild_application_quota: i32,
    /// PDB: `GuildJoinTicketListPerGuild::_maxGuildInvitationQuota`.
    pub max_guild_invitation_quota: i32,
    /// PDB: `GuildJoinTicketListPerGuild::_maxGuildJoinTicketQuota`.
    pub max_guild_join_ticket_quota: i32,
    /// PDB: `GuildJoinTicketListPerGuild::_timeStamp`.
    pub time_stamp: i64,
    /// PDB: `GuildJoinTicketListPerGuild::_inProgress`.
    pub in_progress: bool,
}

impl GuildJoinTicketListPerGuild {
    /// PDB: `GuildJoinTicketListPerGuild::GuildJoinTicketListPerGuild` (GameDaemon 0x118370). All fields are 0.
    pub const fn new() -> Self {
        Self {
            guild_id: 0,
            ticket_list: [None; 50],
            guild_application_count: 0,
            guild_invitation_count: 0,
            max_guild_application_quota: 0,
            max_guild_invitation_quota: 0,
            max_guild_join_ticket_quota: 0,
            time_stamp: 0,
            in_progress: false,
        }
    }
}

impl Default for GuildJoinTicketListPerGuild {
    fn default() -> Self {
        Self::new()
    }
}

/// PDB: `GUILDUNIFORMSTATE`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(i8)]
pub enum GuildUniformState {
    /// PDB: `GUILDUNIFORMSTATE_INVALID`.
    #[default]
    Invalid = 0,
    /// PDB: `GUILDUNIFORMSTATE_CONTRACTED`.
    Contracted = 1,
    /// PDB: `GUILDUNIFORMSTATE_READY_TO_MAKE`.
    ReadyToMake = 2,
    /// PDB: `GUILDUNIFORMSTATE_IN_MAKING`.
    InMaking = 3,
    /// PDB: `GUILDUNIFORMSTATE_MAKED`.
    Maked = 4,
    /// PDB: `GUILDUNIFORMSTATE_REGISTERED`.
    Registered = 5,
}

/// PDB: `GuildUniform` (only the state).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildUniform {
    /// PDB: `GuildUniform::_state`.
    pub state: GuildUniformState,
}

impl GuildUniform {
    /// PDB: `GuildUniform::EnableRegisterGuildUniform` (GameDaemon 0x131db0).
    pub fn enable_register_guild_uniform(&self) -> bool {
        self.state == GuildUniformState::Maked
    }
}

/// PDB: `GuildUniformManager`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildUniformManager {
    /// PDB: `GuildUniformManager::_uniformList`. `None` is a null pointer.
    pub uniform_list: [Option<GuildUniform>; 10],
    /// PDB: `GuildUniformManager::_uniformTotalCount`.
    pub uniform_total_count: i8,
}

impl GuildUniformManager {
    /// PDB: `GuildUniformManager::GetRegisteredUniformCount` (GameDaemon 0x1324a0).
    ///
    /// The number of registered uniforms in the first `_uniformTotalCount` entries.
    pub fn get_registered_uniform_count(&self) -> i32 {
        let total = usize::try_from(self.uniform_total_count).unwrap_or(0);
        let count = self
            .uniform_list
            .iter()
            .take(total)
            .flatten()
            .filter(|u| u.state == GuildUniformState::Registered)
            .count();
        i32::try_from(count).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedDay;

    impl LocalTimeOps for FixedDay {
        fn local_day_time(&self, now: i64, hour: i32, min: i32, sec: i32) -> Option<i64> {
            if now < 0 {
                return None;
            }
            let day = now - now.rem_euclid(86_400);
            Some(day + i64::from(hour) * 3600 + i64::from(min) * 60 + i64::from(sec))
        }
    }

    #[test]
    fn banish_reset_time_branches() {
        let day = 10 * 86_400;
        assert_eq!(
            guild_get_banish_open_guild_member_count_reset_time(&FixedDay, -1, 6),
            0
        );
        assert_eq!(
            guild_get_banish_open_guild_member_count_reset_time(&FixedDay, day + 7 * 3600, 6),
            day + 6 * 3600
        );
        assert_eq!(
            guild_get_banish_open_guild_member_count_reset_time(&FixedDay, day + 5 * 3600, 6),
            day + 6 * 3600 - 86_400
        );
    }

    #[test]
    fn find_member_branches() {
        let mut g = GuildMembers::default();
        g.guild_member[3] = 42;
        g.waiting_guild_member[99] = 43;
        assert_eq!(g.find_by_pc_db_id(42), -1);
        assert_eq!(g.find_by_pc_db_id_in_waiting(43), -1);
        g.guild_member_count = 1;
        g.waiting_guild_member_count = 1;
        assert_eq!(g.find_by_pc_db_id(42), 3);
        assert_eq!(g.find_by_pc_db_id(7), -1);
        assert_eq!(g.find_by_pc_db_id_in_waiting(43), 99);
        assert_eq!(g.find_by_pc_db_id_in_waiting(7), -1);
    }

    #[test]
    fn guild_contribution_reset() {
        let mut c = GuildContribution {
            base: NpcContribution { total_damage: 5 },
            contribution_list_count: 2,
            attack_order: 3,
            ..GuildContribution::default()
        };
        c.contribution_list[1].damage[0] = 9;
        c.reset();
        assert_eq!(c, GuildContribution::default());
    }

    #[test]
    fn find_by_pc_name_branches() {
        let mut g = GuildMembers {
            guild_member_name: vec![Vec::new(), crate::wide::utf16("Abc")],
            ..GuildMembers::default()
        };
        assert_eq!(g.find_by_pc_name(&crate::wide::utf16("abc")), -1, "count 0");
        g.guild_member_count = 1;
        assert_eq!(g.find_by_pc_name(&crate::wide::utf16("aBC")), 1);
        assert_eq!(g.find_by_pc_name(&crate::wide::utf16("x")), -1);
    }

    #[test]
    fn guild_contribution_top_and_total() {
        let mut c = GuildContribution::default();
        c.contribution_list[0].guild_id = 77;
        c.contribution_list[0].damage = [1, 2];
        assert_eq!((c.top_contribution_group_id(), c.total_damage()), (0, 0), "empty");
        c.contribution_list_count = 1;
        assert_eq!((c.top_contribution_group_id(), c.total_damage()), (77, 2));
    }

    #[test]
    fn faction_contribution_reset_and_total() {
        let mut f = FactionContribution {
            base: NpcContribution { total_damage: 3 },
            first_attack_faction: 1,
            main_faction1_damage: [5, 50],
            main_faction2_damage: [4, 40],
        };
        assert_eq!(f.total_damage(), 50, "faction 1");
        f.main_faction2_damage[0] = 6;
        assert_eq!(f.total_damage(), 40, "faction 2");
        f.reset();
        assert_eq!(f, FactionContribution::default());
        f.first_attack_faction = 0;
        assert_eq!(f.total_damage(), 0, "no top faction");
    }

    #[test]
    fn top_contribution_group_branches() {
        let mut f = FactionContribution {
            first_attack_faction: 2,
            ..FactionContribution::default()
        };
        assert_eq!(f.top_contribution_group_id(), 2);
        f.main_faction1_damage[0] = 5;
        assert_eq!(f.top_contribution_group_id(), 1);
        f.main_faction2_damage[0] = 6;
        assert_eq!(f.top_contribution_group_id(), 2);
        f.first_attack_faction = 1;
        f.main_faction2_damage[0] = 5;
        assert_eq!(f.top_contribution_group_id(), 1);
    }

    #[test]
    fn guild_craft_branches() {
        let mut c = GuildCraft::default();
        assert!(!c.enable_donation_guild_craft());
        c.state = 1;
        assert!(c.enable_donation_guild_craft());
        c.assentients[2] = GuildCraftAssentient {
            production_type: 4,
            quota: 3,
        };
        c.assentients[5] = GuildCraftAssentient {
            production_type: 4,
            quota: 8,
        };
        assert_eq!(c.get_asseint_guild_craft_quota(4), 3);
        assert_eq!(c.get_asseint_guild_craft_quota(9), 0);
        c.assentients_count = 2;
        assert!(!c.is_completed_guild_craft_donation());
        assert_eq!(c.state, 1);
        c.assentients_completed_count = 2;
        assert!(c.is_completed_guild_craft_donation());
        assert_eq!(c.state, 2);
        c.make_guild_craft(11, 2, 30, 100, 200);
        assert_eq!(c.state, 3);
        assert_eq!(
            (c.product_data_id, c.product_level, c.product_total_amount),
            (11, 2, 30)
        );
        assert_eq!(
            (c.product_remain_amount, c.start_time, c.end_time),
            (30, 100, 200)
        );
    }

    #[test]
    fn join_ticket_constructors_are_zero() {
        assert_eq!(GuildJoinTicket::new(), GuildJoinTicket::default());
        let list = GuildJoinTicketListPerGuild::new();
        assert!(list.ticket_list.iter().all(Option::is_none));
        assert!(!list.in_progress);
    }

    #[test]
    fn uniform_branches() {
        let mut u = GuildUniform {
            state: GuildUniformState::Maked,
        };
        assert!(u.enable_register_guild_uniform());
        u.state = GuildUniformState::Registered;
        assert!(!u.enable_register_guild_uniform());
        let mut m = GuildUniformManager::default();
        m.uniform_list[0] = Some(u);
        m.uniform_list[1] = Some(GuildUniform {
            state: GuildUniformState::Maked,
        });
        m.uniform_list[3] = Some(u);
        assert_eq!(m.get_registered_uniform_count(), 0);
        m.uniform_total_count = 3;
        assert_eq!(m.get_registered_uniform_count(), 1);
        m.uniform_total_count = 4;
        assert_eq!(m.get_registered_uniform_count(), 2);
    }
}
