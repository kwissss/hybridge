use std::time::{Duration, SystemTime};

use super::Core;
use super::calendar::{days_in_month, midnight};
use super::commands::queries::Then;

// The guild's level and age as the last guild info showed them.
#[derive(Default)]
pub(super) struct GuildInfo {
    pub(super) level: Option<u32>,
    pub(super) created: Option<SystemTime>,
    // Hypixel refuses the guild info outside a guild, so it waits for the member list.
    due: bool,
}

impl Core {
    pub(super) fn read_guild_info_once_in_guild(&mut self) {
        self.guild_info.due = true;
    }

    pub(super) fn read_guild_info_if_due(&mut self) {
        if self.bridge_account.in_guild() && std::mem::take(&mut self.guild_info.due) {
            self.query_guild_info(Then::Overview);
        }
    }

    // Any read of the guild info, also a member's /guildinfo. A line that does not read leaves
    // the last value.
    pub(super) fn guild_info_read(&mut self, lines: &[&str]) {
        let info = &mut self.guild_info;
        for line in lines {
            if let Some(level) = level(line) {
                info.level = Some(level);
            }
            if let Some(created) = created(line) {
                info.created = Some(created);
            }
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
