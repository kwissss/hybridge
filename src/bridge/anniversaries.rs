use std::time::{Instant, SystemTime};

use super::answer_style::plural;
use super::calendar::{date, is_leap};
use super::embeds::{GREEN, escaped};
use super::{Action, Card, Chat, Core, Part};

// When a guild member joined the guild. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinDate {
    pub uuid: String,
    pub joined: SystemTime,
    // When the bridge last posted the member's anniversary.
    pub celebrated: Option<SystemTime>,
}

// The full years since the join, if today is their anniversary.
fn years_today(joined: SystemTime, today: (u64, u64, u64)) -> Option<u64> {
    let (year, month, day) = date(joined);
    let (this_year, this_month, this_day) = today;
    // A member who joined on 29 February celebrates on 28 February in other years.
    let day = if (month, day) == (2, 29) && !is_leap(this_year) {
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
        for joined in self.join_dates.values() {
            if joined.celebrated.map(date) == Some(today) {
                continue;
            }
            // A member with a last seen row or in the last guild data is still in the guild.
            let in_guild = self.last_seen.name_of(&joined.uuid).is_some()
                || matches!(self.api_guild(), Some(Ok(guild)) if guild.members.contains_key(&joined.uuid));
            let (Some(years), Some(name), true) = (
                years_today(joined.joined, today),
                self.name_of(&joined.uuid),
                in_guild,
            ) else {
                continue;
            };
            if self.bridge_account.is(name) {
                continue;
            }
            let joined = JoinDate {
                celebrated: Some(wall),
                ..joined.clone()
            };
            due.push((joined, name.to_string(), years));
        }
        let mut actions = Vec::new();
        for (joined, _, _) in &due {
            self.join_dates.insert(joined.uuid.clone(), joined.clone());
        }
        if !due.is_empty() {
            actions.push(self.save_join_dates());
        }
        for (_, name, years) in due {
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
        vec![self.save_join_dates()]
    }

    fn save_join_dates(&self) -> Action {
        let mut dates: Vec<JoinDate> = self.join_dates.values().cloned().collect();
        dates.sort_by(|a, b| a.uuid.cmp(&b.uuid));
        Action::Save(Part::JoinDates(dates))
    }
}
