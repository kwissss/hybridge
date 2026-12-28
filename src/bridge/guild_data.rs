use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks::DAY;
use super::cards::unix;
use super::guild_api::{ApiGuild, ApiMember, Day};
use super::hypixel_answers::Asked;
use super::lookups::{Outcome, Question};
use super::member_list::ListWanted;
use super::{Action, Core, Part, PlayerUuid};

// A guild member's guild experience of one day. Hypixel keeps a day for 7 days, and the store
// keeps it for a year.
#[derive(Debug, Clone, PartialEq)]
pub struct ExperienceDay {
    pub uuid: PlayerUuid,
    pub day: Day,
    pub experience: u64,
}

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
// The daily run of automatic ranks takes guild data up to this old when the reads since failed.
const RUN_MAX_AGE: Duration = DAY;
// Every member can run /top week, so it sends no new read for this long after a failed one.
const FAILED_PAUSE: Duration = Duration::from_secs(300);

// How far the guild data is, for a page or a run that reads it.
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

    pub(super) fn waiting_for_run(self, now: Instant) -> Option<&'static str> {
        match self {
            Self::Old(at) if now.duration_since(at) >= RUN_MAX_AGE => Some(FAILED),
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
    // When the last read went out, also before a restart.
    read_at: Option<SystemTime>,
    // The Hypixel API's answer to a read is on its way.
    asking: bool,
    // The member list that a read asked for is on its way.
    listing: bool,
}

impl GuildData {
    pub(super) fn new(read_at: Option<SystemTime>) -> Self {
        Self {
            read_at,
            ..Self::default()
        }
    }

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

    pub(super) fn good_for_run(&self, now: Instant) -> bool {
        (self.last.as_ref())
            .is_some_and(|read| read.guild.is_some() && now.duration_since(read.at) < RUN_MAX_AGE)
    }

    pub(super) fn member(&self, uuid: PlayerUuid) -> Option<&ApiMember> {
        self.last.as_ref()?.guild.as_ref()?.members.get(&uuid)
    }

    pub(super) fn listing(&self) -> bool {
        self.listing
    }

    pub(super) fn reading(&self) -> bool {
        self.asking || self.listing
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
    // Hypixel's API policy allows guild activity tracking with the guild owner's key at about one
    // request an hour at most. So only the opening of a page or a member card that shows the
    // guild data, /top week, !nextrank, the daily run of automatic ranks, a member list with old
    // names, and this read a day after the last one read it, never another timer. Outside a guild
    // the read would fail and use up the day, so it waits for the member list to show the account
    // in one.
    pub(super) fn guild_data_tick(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let due = self
            .guild_data
            .read_at
            .is_none_or(|at| wall.duration_since(at).unwrap_or_default() > DAY);
        if !due || !self.bridge_account.in_guild() || self.account_uuid_with_lookups_on().is_none()
        {
            return vec![];
        }
        self.ask_guild_data(Asked::InBackground, now)
    }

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
    pub(super) fn read_guild_data(&mut self, asked: Asked, now: Instant) -> Vec<Action> {
        self.guild_data.listing = true;
        self.want_member_list(ListWanted::Fresh, now);
        self.ask_guild_data(asked, now)
    }

    // A member card and /top week show the member list that the bridge keeps, so they read only
    // the guild data.
    pub(super) fn ask_guild_data(&mut self, asked: Asked, now: Instant) -> Vec<Action> {
        let Some(uuid) = self.account_uuid_with_lookups_on() else {
            self.guild_data.last = None;
            self.guild_data.failed_at = None;
            self.guild_data.asking = false;
            return vec![];
        };
        self.guild_data.asking = true;
        let outcomes = self.lookups.ask(Question::Guild(uuid), now);
        let mut actions = Vec::new();
        // A cached answer reads nothing from the API, so the day counts from the last real read.
        if outcomes
            .iter()
            .any(|outcome| matches!(outcome, Outcome::Fetch(_)))
        {
            let wall = self.wall_time(now);
            self.guild_data.read_at = Some(wall);
            actions.push(Action::Save(Part::LastGuildDataRead(Some(wall))));
        }
        actions.extend(self.asked_outcomes(outcomes, asked, now));
        actions
    }

    // The guild data names no member, so the player directory names the members whom the
    // bridge never saw. Today's experience still grows, so a later read overwrites it.
    pub(super) fn guild_data_read(
        &mut self,
        read: Result<GuildRead, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        self.guild_data.asking = false;
        self.guild_data.failed_at = read.is_err().then_some(now);
        let Ok(read) = read else {
            return actions;
        };
        // The cached answer of the kept read would bring back the members who left since, and
        // the old join date of a member who came back.
        if (self.guild_data.last.as_ref()).is_some_and(|last| last.at == read.at) {
            return actions;
        }
        if let Some(guild) = &read.guild {
            self.guild_data_ranks(guild.ranks.clone());
            let mut days = Vec::new();
            for (uuid, member) in &guild.members {
                actions.extend(self.joined_on(*uuid, member.joined));
                self.find_name(*uuid);
                days.extend(member.days.iter().map(|(day, experience)| ExperienceDay {
                    uuid: *uuid,
                    day: day.clone(),
                    experience: *experience,
                }));
            }
            if !days.is_empty() {
                days.sort_by(|a, b| (a.uuid, &a.day).cmp(&(b.uuid, &b.day)));
                actions.push(Action::Save(Part::GuildExperience(days)));
            }
        }
        self.guild_data.last = Some(read);
        actions.extend(self.old_names_read(now));
        actions
    }

    // The member list came, or Hypixel did not show it.
    pub(super) fn guild_data_listed(&mut self) {
        self.guild_data.listing = false;
    }
}
