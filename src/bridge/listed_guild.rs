use std::time::{Duration, SystemTime};

use super::Core;
use super::calendar::{days_in_month, midnight};
use super::cards::{escaped, unix};
use super::chat_line::{self, ChatLine, ListLine};

// Hypixel's limit of members in a guild, as /g info shows it: "Members: 56/125".
const MEMBER_LIMIT: u32 = 125;

// The guild's name, size, level, and age as the last member list and guild info showed them.
#[derive(Default)]
pub(super) struct ListedGuild {
    // From the member list.
    name: Option<String>,
    members: Option<u32>,
    online: Option<u32>,
    // From the guild info.
    level: Option<u32>,
    created: Option<SystemTime>,
    // Hypixel refuses the guild info outside a guild, so it waits for the member list.
    info_due: bool,
}

impl Core {
    // A list without the name or a count leaves the last one.
    pub(super) fn guild_listed(&mut self, lines: &[&str]) {
        let (mut name, mut total, mut online) = (None, None, None);
        for line in lines {
            match chat_line::parse(line) {
                Some(ChatLine::List(ListLine::Name(listed))) => name = Some(listed),
                Some(ChatLine::List(ListLine::Total(count))) => total = Some(count),
                Some(ChatLine::List(ListLine::Online(count))) => online = Some(count),
                _ => {}
            }
        }
        if let (Some(name), Some(total), Some(online)) = (name, total, online) {
            let guild = &mut self.listed_guild;
            guild.name = Some(name);
            guild.members = Some(total);
            guild.online = Some(online);
        }
    }

    pub(super) fn read_guild_info_once_in_guild(&mut self) {
        self.listed_guild.info_due = true;
    }

    pub(super) fn read_guild_info_if_due(&mut self) {
        if self.bridge_account.in_guild() && std::mem::take(&mut self.listed_guild.info_due) {
            self.query_guild_info();
        }
    }

    // Any read of the guild info, also a member's /guildinfo. A line that does not read leaves
    // the last value.
    pub(super) fn guild_info_read(&mut self, lines: &[&str]) {
        let guild = &mut self.listed_guild;
        for line in lines {
            if let Some(level) = level(line) {
                guild.level = Some(level);
            }
            if let Some(created) = created(line) {
                guild.created = Some(created);
            }
        }
    }

    // The guild's name, and under it a line about the guild, while the account is in it.
    pub(super) fn overview_title(&self) -> String {
        let guild = &self.listed_guild;
        match &guild.name {
            Some(name) if !self.bridge_account.outside_guild() => {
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
                format!("## {}\n-# {}", escaped(name), about.join(" · "))
            }
            _ => "## Hybridge settings".into(),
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
