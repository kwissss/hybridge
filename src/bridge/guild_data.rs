use std::time::{Duration, Instant, SystemTime};

use super::cards::unix;
use super::guild_api::{ApiGuild, ApiMember};
use super::guild_ranks::NamedRanks;
use super::hypixel_answers::Asked;
use super::member_list::ListWanted;
use super::questions::Question;
use super::{Action, Cause, Core, PlayerUuid};

// The guild as the Hypixel API showed it at a read.
pub(super) struct GuildRead {
    // None when the bridge account is in no guild.
    pub guild: Option<ApiGuild>,
    // When the API gave it, also for an answer from the cache.
    pub at: Instant,
}

const READING: &str = "Still reading the guild data from the Hypixel API.";
const FAILED: &str = "The Hypixel API didn't answer, so the guild data is missing.";
const NO_GUILD: &str =
    "Hypixel shows the bridge account in no guild, so the guild data is missing.";
// Every member can run /top week, !gexp, and !nextrank, so they send no new read for this long after
// a failed one.
const FAILED_PAUSE: Duration = Duration::from_secs(300);

// How far the guild data is, for a page or a command that reads it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum GuildDataState {
    Ready,
    // The last read failed, and the read at this time is the last good one.
    Old(Instant),
    Reading,
    Failed,
    NoGuild,
    // No read asked, such as without a key.
    Unread,
}

impl GuildDataState {
    // Why the guild data is not ready. A reader that needs it waits also when it was never read.
    pub(super) fn waiting(self) -> Option<&'static str> {
        match self {
            Self::Ready | Self::Old(_) => None,
            Self::Reading | Self::Unread => Some(READING),
            Self::Failed => Some(FAILED),
            Self::NoGuild => Some(NO_GUILD),
        }
    }

    // The same with the text of a limit that held the read back, which names the wait.
    pub(super) fn waiting_with(self, limit: Option<&str>) -> Option<&str> {
        match self {
            Self::Failed => limit.or(self.waiting()),
            _ => self.waiting(),
        }
    }
}

pub(super) fn guild_data_note(at: SystemTime) -> String {
    format!("-# The guild data is from <t:{}:R>.", unix(at))
}

pub(super) fn old_guild_data_note(at: SystemTime) -> String {
    format!(
        "-# The Hypixel API didn't answer, so the guild data is from <t:{}:R>.",
        unix(at)
    )
}

#[derive(Default)]
pub(super) struct GuildData {
    // The last good read. None before the first, and without a key.
    last: Option<GuildRead>,
    // When the last read failed. None after a good one.
    failed_at: Option<Instant>,
    // Why it failed. None after a good one.
    failure: Option<String>,
    // The Hypixel API's answer to a read is on its way.
    asking: bool,
    // What asked for the member list that is on its way, the first one when several did. None when
    // no read asked for a list.
    listing: Option<Cause>,
}

impl GuildData {
    pub(super) fn last(&self) -> Option<&GuildRead> {
        self.last.as_ref()
    }

    // A good answer counts while a new read is on its way, and after a failed one.
    pub(super) fn state(&self) -> GuildDataState {
        match &self.last {
            Some(GuildRead { guild: Some(_), at }) if self.failed_at.is_some() => {
                GuildDataState::Old(*at)
            }
            Some(GuildRead { guild: Some(_), .. }) => GuildDataState::Ready,
            Some(GuildRead { guild: None, .. }) => GuildDataState::NoGuild,
            None if self.asking => GuildDataState::Reading,
            None if self.failed_at.is_some() => GuildDataState::Failed,
            None => GuildDataState::Unread,
        }
    }

    // For the people who get their answer while a limit holds the read back: the state of a failed
    // read.
    pub(super) fn state_without_read(&self) -> GuildDataState {
        match &self.last {
            Some(GuildRead { guild: Some(_), at }) => GuildDataState::Old(*at),
            Some(GuildRead { guild: None, .. }) => GuildDataState::NoGuild,
            None => GuildDataState::Failed,
        }
    }

    pub(super) fn failure(&self) -> Option<&str> {
        self.failure.as_deref()
    }

    // A limit held the read back, and nobody waits for it any more.
    pub(super) fn read_dropped(&mut self) {
        self.asking = false;
    }

    // False while a new read is on its way, because its answer needs no other request.
    pub(super) fn failed_lately(&self, now: Instant) -> bool {
        !self.asking && self.failed_within(FAILED_PAUSE, now)
    }

    pub(super) fn failed_within(&self, pause: Duration, now: Instant) -> bool {
        (self.failed_at).is_some_and(|at| now.duration_since(at) < pause)
    }

    pub(super) fn asking(&self) -> bool {
        self.asking
    }

    pub(super) fn member(&self, uuid: PlayerUuid) -> Option<&ApiMember> {
        self.last.as_ref()?.guild.as_ref()?.members.get(&uuid)
    }

    pub(super) fn listing(&self) -> bool {
        self.listing.is_some()
    }

    // The guild data stays until the next read, so a leave or kick since then removes the member.
    pub(super) fn member_left(&mut self, uuid: PlayerUuid) {
        if let Some(GuildRead {
            guild: Some(guild), ..
        }) = &mut self.last
        {
            guild.members.remove(&uuid);
        }
    }
}

impl Core {
    // Whether a read that a member's command causes may go out.
    pub(super) fn may_ask_guild_data(&self, now: Instant) -> bool {
        self.account_uuid_with_lookups_on().is_some()
            && self.bridge_account.in_guild()
            && !self.guild_data.failed_lately(now)
    }

    fn account_uuid_with_lookups_on(&self) -> Option<PlayerUuid> {
        self.bridge_account
            .uuid()
            .filter(|_| self.settings.lookups())
    }

    // A read asks for a fresh member list too.
    pub(super) fn read_guild_data(&mut self, cause: Cause, now: Instant) -> Vec<Action> {
        self.guild_data.listing.get_or_insert(cause.clone());
        self.want_member_list(ListWanted::Fresh, now);
        self.ask_guild_data(Asked::BySomebody, cause, now)
    }

    // For the page of a rank menu. The member list names no rank that no member holds, so the page
    // needs the guild data and no fresh list.
    pub(super) fn read_guild_ranks(&mut self, cause: Cause, now: Instant) -> Vec<Action> {
        if !self.may_ask_guild_data(now) {
            return vec![];
        }
        self.ask_guild_data(Asked::BySomebody, cause, now)
    }

    // Hypixel's API policy allows a read of the guild that nobody asked for only to sync the Discord
    // roles, so no timer sends one.
    // A member card and /top week show the member list that the bridge keeps, so they read only
    // the guild data.
    pub(super) fn ask_guild_data(
        &mut self,
        asked: Asked,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        let Some(uuid) = self.account_uuid_with_lookups_on() else {
            self.guild_data.last = None;
            self.guild_data.failed_at = None;
            self.guild_data.failure = None;
            self.guild_data.asking = false;
            return vec![];
        };
        if matches!(asked, Asked::BySomebody) && self.guild_ranks_outdated(now) {
            self.lookups.forget_guild();
        }
        self.guild_data.asking = true;
        self.ask_hypixel_as(Question::Guild(uuid), asked, cause, now)
    }

    // The list or a rank change shows members whose join the bridge did not see. The kept answer can
    // be from before that join, so the next question reads the guild. A page that asked for this
    // list got the kept answer already, so it asks again.
    pub(super) fn joins_missed(&mut self, unseen: &[PlayerUuid], now: Instant) -> Vec<Action> {
        for uuid in unseen {
            self.lookups.outside_refusals.joined(*uuid, now);
        }
        if unseen
            .iter()
            .all(|uuid| self.join_dates.of(*uuid).is_some())
        {
            return vec![];
        }
        self.lookups.forget_guild();
        let Some(cause) = self.guild_data.listing.clone() else {
            return vec![];
        };
        if !self.may_ask_guild_data(now) {
            return vec![];
        }
        self.ask_guild_data(Asked::BySomebody, cause, now)
    }

    // The last answer named ranks that do not count: Hypixel did not find one of them, or they are of
    // another guild. The API can give such an answer again for a while, so a new read waits as after
    // a failed one.
    fn guild_ranks_outdated(&self, now: Instant) -> bool {
        self.guild_ranks().named().ranks.is_empty()
            && (self.guild_data.last.as_ref()).is_some_and(|read| {
                (read.guild.as_ref()).is_some_and(|guild| !guild.ranks.is_empty())
                    && now.duration_since(read.at) >= FAILED_PAUSE
            })
    }

    // The guild data names no member, so the player directory names the members whom the
    // bridge never saw.
    pub(super) fn guild_data_read(
        &mut self,
        read: Result<GuildRead, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        self.guild_data.asking = false;
        self.guild_data.failed_at = read.is_err().then_some(now);
        self.guild_data.failure = read.as_ref().err().cloned();
        let Ok(read) = read else {
            return actions;
        };
        // The members and the ranks of a guild that no admin confirmed do not count.
        if (read.guild.as_ref()).is_some_and(|guild| self.guild_not_counted(&guild.name)) {
            return actions;
        }
        // The cached answer of the kept read would bring back the members who left since, and
        // the old join date of a member who came back.
        if (self.guild_data.last.as_ref()).is_some_and(|last| last.at == read.at) {
            return actions;
        }
        if let Some(guild) = &read.guild {
            actions.extend(self.guild_data_ranks(NamedRanks {
                guild: guild.name.clone(),
                ranks: guild.ranks.clone(),
            }));
            for (uuid, member) in &guild.members {
                actions.extend(self.joined_on(*uuid, member.joined));
                self.find_name(*uuid);
            }
        }
        self.guild_data.last = Some(read);
        actions.extend(self.old_names_read(now));
        actions
    }

    // The member list came, or Hypixel did not show it.
    pub(super) fn guild_data_listed(&mut self) {
        self.guild_data.listing = None;
    }
}
