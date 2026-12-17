use std::time::{Instant, SystemTime};

use super::answer_style::plural;
use super::embeds::{GREEN, escaped, unix};
use super::{Action, Card, Chat, Core};

// When a guild member joined the guild. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinDate {
    pub uuid: String,
    pub joined: SystemTime,
    // When the bridge last posted the member's anniversary.
    pub celebrated: Option<SystemTime>,
}

// The UTC date of the time as year, month, and day.
fn date(time: SystemTime) -> (u64, u64, u64) {
    // Days from 0000-03-01, in years that start in March, so that the leap day comes last.
    let days = unix(time) / 86_400 + 719_468;
    let (era, day_of_era) = (days / 146_097, days % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = era * 400 + year_of_era + u64::from(month <= 2);
    (year, month, day)
}

// The full years since the join, if today is their anniversary.
fn years_today(joined: SystemTime, today: (u64, u64, u64)) -> Option<u64> {
    let (year, month, day) = date(joined);
    let (this_year, this_month, this_day) = today;
    let leap = this_year % 4 == 0 && (this_year % 100 != 0 || this_year % 400 == 0);
    // A member who joined on 29 February celebrates on 28 February in other years.
    let day = if (month, day) == (2, 29) && !leap {
        28
    } else {
        day
    };
    (this_year > year && (this_month, this_day) == (month, day)).then(|| this_year - year)
}

impl Core {
    // Hypixel's API policy allows no timer to read the guild, so the check reads only the join
    // dates that the bridge stored. A missed day stays missed.
    pub(super) fn anniversaries_tick(&mut self, now: Instant) -> Vec<Action> {
        if !self.connections.ready() {
            return vec![];
        }
        let wall = self.wall_time(now);
        let today = date(wall);
        let mut due = Vec::new();
        for joined in self.join_dates.values_mut() {
            if joined.celebrated.map(date) == Some(today) {
                continue;
            }
            // Only a member with a last seen row is still in the guild under a known name.
            let (Some(years), Some(name)) = (
                years_today(joined.joined, today),
                self.last_seen.name_of(&joined.uuid),
            ) else {
                continue;
            };
            joined.celebrated = Some(wall);
            due.push((joined.clone(), name.to_string(), years));
        }
        let mut actions = Vec::new();
        for (joined, name, years) in due {
            actions.push(Action::SaveJoinDate(joined));
            let text = format!(
                "{name} joined the guild {} ago today.",
                plural(years, "year")
            );
            if let Some(channel) = self.settings.guild_channel {
                let section = format!("### 🎉 {}", escaped(&text));
                let card = Card::new(GREEN, Some(&name), vec![section], Vec::new());
                actions
                    .extend(self.post_after_batches(channel, Action::PostCard { channel, card }));
            }
            self.answer_in_game(Some(Chat::Guild), text);
        }
        actions
    }

    // A rejoin brings a new join date, and the guild data corrects the time of a join line.
    pub(super) fn joined_on(&mut self, uuid: &str, joined: SystemTime) -> Vec<Action> {
        if self
            .join_dates
            .get(uuid)
            .is_some_and(|date| date.joined == joined)
        {
            return vec![];
        }
        let date = self
            .join_dates
            .entry(uuid.to_string())
            .or_insert_with(|| JoinDate {
                uuid: uuid.to_string(),
                joined,
                celebrated: None,
            });
        date.joined = joined;
        vec![Action::SaveJoinDate(date.clone())]
    }
}
