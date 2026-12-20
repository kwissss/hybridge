use std::time::{Duration, SystemTime};

use super::Core;
use super::calendar::{days_in_month, midnight};
use super::cards::unix;
use super::discord_text::OutsideText;
use super::game_permissions::PermissionsRead;
use super::guild_info::GuildInfoRead;
use super::guild_reads::GuildList;

// Hypixel's limit of members in a guild, as /g info shows it: "Members: 56/125".
const MEMBER_LIMIT: u32 = 125;

// What Hypixel last showed about the bridge account's guild. Each read that shows a fact
// replaces it, and a read that does not show it leaves the last one.
#[derive(Default)]
pub(super) struct ShownGuild {
    name: Option<OutsideText>,
    members: Option<u32>,
    online: Option<u32>,
    level: Option<u32>,
    created: Option<SystemTime>,
    // Hypixel refuses the guild info and the permissions outside a guild, so after a login or a
    // join they wait for the member list to show the account in one.
    reads_due: bool,
}

impl ShownGuild {
    // The name stays after Hypixel showed the account outside the guild, so /leave can name it.
    pub(super) fn name(&self) -> Option<&OutsideText> {
        self.name.as_ref()
    }

    // A read that shows the name and none of the other facts.
    pub(super) fn name_shown(&mut self, name: String) {
        self.name = Some(name.into());
    }

    pub(super) fn listed(&mut self, list: &GuildList) {
        if let Some(name) = &list.name {
            self.name = Some(name.into());
        }
        if let (Some(total), Some(online)) = (list.total, list.online) {
            self.members = Some(total);
            self.online = Some(online);
        }
    }

    // Any read of the guild info, also a member's /guildinfo.
    pub(super) fn informed(&mut self, lines: &[&str]) {
        // Hypixel centers the guild's name at the top of its info.
        if let Some(name) = lines.first() {
            self.name = Some((*name).into());
        }
        for line in lines {
            if let Some(level) = level(line) {
                self.level = Some(level);
            }
            if let Some(created) = created(line) {
                self.created = Some(created);
            }
        }
    }

    // The account's own join line. The earlier guild's facts would be wrong now, as after a
    // leave. Only the first line of a join is new, and only the account's own line names the
    // guild.
    pub(super) fn joined(&mut self, new: bool, name: Option<String>) {
        if new {
            *self = Self {
                reads_due: true,
                ..Self::default()
            };
        }
        if self.name.is_none() {
            self.name = name.map(OutsideText::from);
        }
    }

    pub(super) fn read_once_in_guild(&mut self) {
        self.reads_due = true;
    }
}

impl Core {
    // The guild's name, while Hypixel has not shown the account outside it.
    pub(super) fn current_guild(&self) -> Option<&OutsideText> {
        match self.bridge_account.outside_guild() {
            true => None,
            false => self.shown_guild.name(),
        }
    }

    pub(super) fn send_reads_due(&mut self) {
        if self.bridge_account.in_guild() && std::mem::take(&mut self.shown_guild.reads_due) {
            self.read_in_game(PermissionsRead);
            self.read_in_game(GuildInfoRead::Overview);
        }
    }

    // The guild's name, and under it a line about the guild, while the account is in it.
    pub(super) fn overview_title(&self) -> String {
        let guild = &self.shown_guild;
        match self.current_guild() {
            Some(name) => {
                let about: Vec<String> = [
                    Some("Hybridge settings".to_string()),
                    guild.level.map(|level| format!("Level {level}")),
                    guild
                        .members
                        .map(|members| format!("{members}/{MEMBER_LIMIT} members")),
                    guild.online.map(|online| format!("{online} online")),
                    guild
                        .created
                        .map(|created| format!("since <t:{}:D>", unix(created))),
                ]
                .into_iter()
                .flatten()
                .collect();
                format!("## {name}\n-# {}", about.join(" · "))
            }
            None => "## Hybridge settings".into(),
        }
    }
}

// "Guild Level: 54 (47% to Level 55)"
fn level(line: &str) -> Option<u32> {
    line.strip_prefix("Guild Level: ")?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

// "Created: 2025-03-27 18:14 GMT"
fn created(line: &str) -> Option<SystemTime> {
    let (date, time) = line
        .strip_prefix("Created: ")?
        .strip_suffix(" GMT")?
        .split_once(' ')?;
    let mut date = date.splitn(3, '-').map(|part| part.parse::<u64>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    let (hour, minute) = time.split_once(':')?;
    let (hour, minute): (u64, u64) = (hour.parse().ok()?, minute.parse().ok()?);
    let valid = year >= 1970
        && (1..=12).contains(&month)
        && (1..=days_in_month(year, month)).contains(&day)
        && hour < 24
        && minute < 60;
    valid.then(|| midnight(year, month, day) + Duration::from_secs(hour * 3600 + minute * 60))
}
