use std::time::{Duration, SystemTime};

use super::answer_style::thousands;
use super::last_seen::Presence;
use super::{Core, InactivityNotice, Link, PlayerUuid, Rank};

const DAY: Duration = Duration::from_secs(86_400);

// What the bridge knows about one guild member, from the modules that keep each fact.
pub(super) struct MemberFacts<'a> {
    pub rank: Option<&'a Rank>,
    pub presence: Presence,
    pub link: Option<&'a Link>,
    pub away: Option<&'a InactivityNotice>,
    // In the 7 days of the last guild data, if it lists the member.
    pub experience: Option<u64>,
    // The join date that the bridge keeps, from the join line and the guild data.
    pub joined: Option<SystemTime>,
    pub bridge_account: bool,
}

impl MemberFacts<'_> {
    // Full days since the join date.
    pub(super) fn days_in_guild(&self, wall: SystemTime) -> Option<u64> {
        let since = wall.duration_since(self.joined?).unwrap_or_default();
        Some(since.as_secs() / DAY.as_secs())
    }

    pub(super) fn week_experience(&self) -> Option<String> {
        self.experience
            .map(|experience| format!("{} guild experience in 7 days", thousands(experience)))
    }
}

impl Core {
    pub(super) fn member_facts(&self, uuid: PlayerUuid) -> MemberFacts<'_> {
        let link = self.link_of_uuid(uuid);
        MemberFacts {
            rank: self.listed_rank(uuid),
            presence: self.presence(uuid),
            link,
            away: link.and_then(|link| self.inactivity_notice(link.discord)),
            experience: self.guild_data.member(uuid).map(|member| member.experience),
            joined: self.join_dates.of(uuid).map(|date| date.joined),
            bridge_account: self.bridge_account.is(uuid),
        }
    }
}
