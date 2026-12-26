use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

use super::{
    Action, Art, Ban, BanCard, Change, ColeweightChange, ColeweightHistory, Competition,
    CompetitionChange, Departure, DiceCount, Downtime, ExperienceDay, GivenRank, GracePeriod,
    HeadArt, InactivityGrace, InactivityNotice, Invite, JoinDate, LimitUse, Link, MotdSchedule,
    PendingApproval, PendingDemotion, PlayerName, PlayerUuid, RankRule, Recommended, Refusal,
    RolePermissions, Seen, SkyBlockLevel, WaitingRemovals, WaitlistState,
};

// The rows of a table keyed by player that changed since the last save.
#[derive(Debug, Clone, PartialEq)]
pub struct RowChanges<T> {
    pub written: Vec<T>,
    pub removed: Vec<PlayerUuid>,
}

impl<T> RowChanges<T> {
    // A save of the removed rows, or none without a row. The order follows the UUIDs, not the
    // order of a HashMap.
    pub(super) fn removed(
        mut removed: Vec<PlayerUuid>,
        part: impl FnOnce(RowChanges<T>) -> Part,
    ) -> Vec<Action> {
        if removed.is_empty() {
            return vec![];
        }
        removed.sort();
        vec![Action::Save(part(RowChanges {
            written: vec![],
            removed,
        }))]
    }
}

// One line gives a table both its field and its part, so the store cannot load a table that
// it never saves, or save one that it never loads. A line with `=> Changes` saves only the
// changed rows of its table, as that type holds them. A line after the `;` gives only a part,
// for a table that the store saves and the bridge never loads.
macro_rules! kept_state {
    (@part $type:ty) => { $type };
    (@part $type:ty, $changes:ty) => { $changes };
    (
        $($part:ident $field:ident: $type:ty $(=> $changes:ty)?,)*
        ;
        $($saved:ident $saved_field:ident: $saved_type:ty,)*
    ) => {
        // Without Default outside the tests, the store's loader names every part.
        #[cfg_attr(test, derive(Default))]
        pub struct Kept {
            $(pub $field: $type,)*
            // The latest changes on /config, newest first. Action::SaveSetting writes a
            // setting's change with the setting, and Action::RecordChange a change of kept
            // state, so the change history is no part.
            pub history: Vec<Change>,
        }

        // A part of the kept state, whole, which replaces the part that the store holds, or
        // the changes to it.
        #[derive(Debug, Clone, PartialEq)]
        pub enum Part {
            $($part(kept_state!(@part $type $(, $changes)?)),)*
            $($saved($saved_type),)*
        }

        impl Part {
            pub fn name(&self) -> &'static str {
                match self {
                    $(Part::$part(_) => concat!("save_", stringify!($field)),)*
                    $(Part::$saved(_) => concat!("save_", stringify!($saved_field)),)*
                }
            }
        }
    };
}

kept_state! {
    Links links: Vec<Link>,
    // Auto-links that their members have not heard about.
    LinkNotices link_notices: Vec<Link>,
    // Removed links that auto-link does not make again.
    LinkRefusals link_refusals: Vec<Refusal>,
    // Game mutes of guild members by UUID, with the time left.
    Mutes mutes: Vec<(PlayerUuid, Duration)>,
    // The table has a row for each guild member, so a save holds only the changed rows.
    LastSeen last_seen: Vec<Seen> => RowChanges<Seen>,
    // The times when the bridge was not running, which last seen times do not cover.
    Downtimes downtimes: Vec<Downtime>,
    Bans bans: Vec<Ban>,
    BanCards ban_cards: Vec<BanCard>,
    Waitlist waitlist: WaitlistState,
    MotdSchedule motd_schedule: Option<MotdSchedule>,
    InactivityNotices inactivity_notices: Vec<InactivityNotice>,
    // The members whom the purge spares after the end of their notice.
    InactivityGraces inactivity_graces: Vec<InactivityGrace>,
    LimitUses limit_uses: Vec<LimitUse>,
    JoinDates join_dates: Vec<JoinDate>,
    Departures departures: Vec<Departure>,
    PendingApprovals pending_approvals: Vec<PendingApproval>,
    // Mojang's answers for the player directory. The table has a row for each name of the last
    // 14 days and each player that the bridge shows, so a save holds only the changed rows.
    PlayerNames player_names: Vec<PlayerName> => RowChanges<PlayerName>,
    RolePermissions role_permissions: Vec<RolePermissions>,
    // Each join role that the bridge gave a linked member, by the member's UUID.
    GivenJoinRoles given_join_roles: Vec<(PlayerUuid, NonZeroU64)>,
    WaitingRoleRemovals waiting_role_removals: WaitingRemovals,
    // The confirmed rules of automatic ranks.
    RankRules rank_rules: Vec<RankRule>,
    // The start of the last daily run of automatic ranks.
    LastRankRun last_rank_run: Option<SystemTime>,
    // A row for each guild member whom a level rule covers, so a save holds only the changed
    // rows.
    SkyBlockLevels skyblock_levels: Vec<SkyBlockLevel> => RowChanges<SkyBlockLevel>,
    // The members with a rank hold.
    RankHolds rank_holds: Vec<PlayerUuid> => RowChanges<PlayerUuid>,
    // Whether the ranks of the members were adopted since demotions for a lost place turned on.
    RanksAdopted ranks_adopted: bool,
    // The last rank that automatic ranks gave or adopted for each member.
    GivenRanks given_ranks: Vec<GivenRank> => RowChanges<GivenRank>,
    GracePeriods grace_periods: Vec<GracePeriod> => RowChanges<GracePeriod>,
    // The automatic demotions that Hypixel has not confirmed.
    PendingDemotions pending_demotions: Vec<PendingDemotion> => RowChanges<PendingDemotion>,
    // The last read of the guild data, for a page, a run, or the daily read.
    LastGuildDataRead last_guild_data_read: Option<SystemTime>,
    // The officers' invites that Hypixel took, with the time left.
    Invites invites: Vec<Invite>,
    // The last SkyBlock version that the bridge read.
    SkyBlockVersion skyblock_version: Option<String>,
    // The bridge's own version that the last online notice or online line stood for.
    AnnouncedVersion announced_version: Option<String>,
    // Whether the bridge account was ever in a guild, which ends the setup's own acceptance of
    // an invitation.
    BeenInGuild been_in_guild: bool,
    // The bridge's Discord server, where /config was first used.
    BridgeServer bridge_server: Option<NonZeroU64>,
    // The bridge's Discord server while the bot is removed from it.
    LeftServer left_server: Option<NonZeroU64>,
    // The recommended items whose button an admin pressed.
    RecommendedPressed recommended_pressed: Vec<Recommended>,
    // The art of each mark that the bridge uploaded, by the emoji's ID.
    MarkArt mark_art: Vec<(NonZeroU64, Art)>,
    HeadArt head_art: Vec<HeadArt>,
    // A row for each player and each of the dice, so a save holds only the changed row.
    DiceStats dice_stats: Vec<DiceCount> => RowChanges<DiceCount>,
    // The last daily read of the coleweight leaderboards and what the reads measured, so a save
    // holds only one change.
    Coleweight coleweight: ColeweightHistory => ColeweightChange,
    // The open competitions, and those that ended in the last 365 days, so a save holds only the
    // changed ones.
    Competitions competitions: Vec<Competition> => CompetitionChange,
    ;
    // The days of each member that a read of the guild data gave, which the store drops after 365
    // days. Rows of members who left stay, because some leave for a short time and come back.
    // Nothing reads the days back yet.
    GuildExperience guild_experience: Vec<ExperienceDay>,
}
