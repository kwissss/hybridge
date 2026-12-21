use std::collections::HashMap;
use std::time::{Instant, SystemTime};

use super::auto_ranks::DAY;
use super::guild_api::{ApiGuild, ApiMember};
use super::lookups::Question;
use super::member_list::ListWanted;
use super::{Action, Core, Part, PlayerUuid, RowChanges};

// A guild member's guild experience of one day, by the date as Hypixel gives it. Hypixel keeps
// a day for 7 days, and the store keeps it for a year.
#[derive(Debug, Clone, PartialEq)]
pub struct ExperienceDay {
    pub uuid: PlayerUuid,
    pub day: String,
    pub experience: u64,
}

// The guild as the Hypixel API showed it at a read.
pub(super) struct GuildRead {
    // Err when the Hypixel API did not answer.
    pub guild: Result<ApiGuild, String>,
    pub at: Instant,
}

const READING: &str = "Still reading the guild data from the Hypixel API.";
const FAILED: &str = "The Hypixel API didn't answer, so the guild data is missing.";

// How far the guild data is, for a page or a run that reads it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum GuildDataState {
    Ready,
    Reading,
    Failed,
    // No read asked, such as without a key.
    Unread,
}

impl GuildDataState {
    // Why the guild data is not ready. A reader that needs it waits also when it was never read.
    pub(super) fn waiting(self) -> Option<&'static str> {
        match self {
            Self::Ready => None,
            Self::Reading | Self::Unread => Some(READING),
            Self::Failed => Some(FAILED),
        }
    }
}

#[derive(Default)]
pub(super) struct GuildData {
    // None before the first read, and without a key.
    last: Option<GuildRead>,
    // When the last read went out, also before a restart.
    read_at: Option<SystemTime>,
    // The kept guild experience by member and day.
    days: HashMap<(PlayerUuid, String), u64>,
    // The Hypixel API's answer to a read is on its way.
    asking: bool,
    // The member list that a read asked for is on its way.
    listing: bool,
}

impl GuildData {
    pub(super) fn new(read_at: Option<SystemTime>, days: Vec<ExperienceDay>) -> Self {
        Self {
            read_at,
            days: days
                .into_iter()
                .map(|day| ((day.uuid, day.day), day.experience))
                .collect(),
            ..Self::default()
        }
    }

    pub(super) fn last(&self) -> Option<&GuildRead> {
        self.last.as_ref()
    }

    // A last answer counts while a new read is on its way, and a failed one does not.
    pub(super) fn state(&self) -> GuildDataState {
        match self.last.as_ref().map(|last| &last.guild) {
            Some(Ok(_)) => GuildDataState::Ready,
            _ if self.asking => GuildDataState::Reading,
            Some(Err(_)) => GuildDataState::Failed,
            None => GuildDataState::Unread,
        }
    }

    pub(super) fn member(&self, uuid: PlayerUuid) -> Option<&ApiMember> {
        self.last.as_ref()?.guild.as_ref().ok()?.members.get(&uuid)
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
            guild: Ok(guild), ..
        }) = &mut self.last
        {
            guild.members.remove(&uuid);
        }
    }
}

impl Core {
    // Hypixel's API policy allows guild activity tracking with the guild owner's key at about one
    // request an hour at most. So only the opening of a page that shows the guild data, the daily
    // run of automatic ranks, and this read a day after the last one read it, never another
    // timer. Outside a guild the read would fail and use up the day, so it waits for the member
    // list to show the account in one.
    pub(super) fn guild_data_tick(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let due = self
            .guild_data
            .read_at
            .is_none_or(|at| wall.duration_since(at).unwrap_or_default() > DAY);
        if !due || !self.bridge_account.in_guild() || self.guild_data_account().is_none() {
            return vec![];
        }
        self.ask_guild_data(now)
    }

    fn guild_data_account(&self) -> Option<PlayerUuid> {
        self.bridge_account
            .uuid()
            .filter(|_| self.settings.lookups())
    }

    // A read asks for a fresh member list too.
    pub(super) fn read_guild_data(&mut self, now: Instant) -> Vec<Action> {
        self.guild_data.listing = true;
        self.want_member_list(ListWanted::Fresh, now);
        self.ask_guild_data(now)
    }

    // The Members page shows the member list that the bridge keeps, so it reads only the guild
    // data.
    pub(super) fn ask_guild_data(&mut self, now: Instant) -> Vec<Action> {
        let Some(uuid) = self.guild_data_account() else {
            self.guild_data.last = None;
            self.guild_data.asking = false;
            return vec![];
        };
        self.guild_data.asking = true;
        let wall = self.wall_time(now);
        self.guild_data.read_at = Some(wall);
        let mut actions = vec![Action::Save(Part::LastGuildDataRead(Some(wall)))];
        actions.extend(self.ask_hypixel(Question::Guild(uuid), now));
        actions
    }

    // The guild data names no member, so the player directory names the members whom the
    // bridge never saw. Today's experience still grows, so a later read saves the days that
    // changed.
    pub(super) fn guild_data_read(
        &mut self,
        guild: Result<ApiGuild, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Ok(guild) = &guild {
            self.guild_data_ranks(guild.ranks.clone());
            let mut days = Vec::new();
            for (uuid, member) in &guild.members {
                actions.extend(self.joined_on(*uuid, member.joined));
                actions.extend(self.find_name(*uuid, now));
                for (day, experience) in &member.days {
                    let kept = self
                        .guild_data
                        .days
                        .insert((*uuid, day.clone()), *experience);
                    if kept != Some(*experience) {
                        days.push(ExperienceDay {
                            uuid: *uuid,
                            day: day.clone(),
                            experience: *experience,
                        });
                    }
                }
            }
            if !days.is_empty() {
                days.sort_by(|a, b| (a.uuid, &a.day).cmp(&(b.uuid, &b.day)));
                actions.push(Action::Save(Part::GuildExperience(RowChanges {
                    written: days,
                    removed: vec![],
                })));
            }
        }
        self.guild_data.last = Some(GuildRead { guild, at: now });
        self.guild_data.asking = false;
        actions
    }

    // The member list came, or Hypixel did not show it.
    pub(super) fn guild_data_listed(&mut self) {
        self.guild_data.listing = false;
    }
}
