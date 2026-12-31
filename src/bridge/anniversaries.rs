use std::collections::HashMap;
use std::time::{Instant, SystemTime};

use super::answer_style::plural;
use super::calendar::{date, is_leap};
use super::cards::GREEN;
use super::discord_text::OutsideText;
use super::member_list::Membership;
use super::{Action, Card, Chat, Core, Part, PlayerUuid};

// When a guild member joined the guild. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinDate {
    pub uuid: PlayerUuid,
    pub joined: SystemTime,
    // When the bridge last posted the member's anniversary.
    pub celebrated: Option<SystemTime>,
}

#[derive(Default)]
pub struct JoinDates {
    by_uuid: HashMap<PlayerUuid, JoinDate>,
}

impl JoinDates {
    pub fn new(dates: Vec<JoinDate>) -> Self {
        let by_uuid = dates.into_iter().map(|date| (date.uuid, date)).collect();
        Self { by_uuid }
    }

    pub(super) fn of(&self, uuid: PlayerUuid) -> Option<&JoinDate> {
        self.by_uuid.get(&uuid)
    }

    // Whether the date changed.
    fn set_joined(&mut self, uuid: PlayerUuid, joined: SystemTime) -> bool {
        if self.of(uuid).is_some_and(|date| date.joined == joined) {
            return false;
        }
        let date = self.by_uuid.entry(uuid).or_insert_with(|| JoinDate {
            uuid,
            joined,
            celebrated: None,
        });
        date.joined = joined;
        true
    }

    fn save(&self) -> Action {
        let mut dates: Vec<JoinDate> = self.by_uuid.values().cloned().collect();
        dates.sort_by_key(|date| date.uuid);
        Action::Save(Part::JoinDates(dates))
    }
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
    // dates that the bridge stored. A missed day stays missed. A member can leave while the
    // bridge is offline, so the check waits for the first member list.
    pub(super) fn anniversaries_tick(&mut self, now: Instant) -> Vec<Action> {
        if !self.connections.ready() || self.guild_unconfirmed() {
            return vec![];
        }
        let wall = self.wall_time(now);
        let today = date(wall);
        let mut due = Vec::new();
        for joined in self.join_dates.by_uuid.values() {
            if joined.celebrated.map(date) == Some(today) {
                continue;
            }
            let (Some(years), Some(name), true) = (
                years_today(joined.joined, today),
                self.name_of(joined.uuid),
                self.membership(joined.uuid) == Membership::In,
            ) else {
                continue;
            };
            if self.bridge_account.is(joined.uuid) {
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
            self.join_dates.by_uuid.insert(joined.uuid, joined.clone());
        }
        if !due.is_empty() {
            actions.push(self.join_dates.save());
        }
        for (joined, name, years) in due {
            let text = format!(
                "{name} joined the guild {} ago today.",
                plural(years, "year")
            );
            if let Some(channel) = self.settings.guild_channel() {
                let section = format!("### 🎉 {}", OutsideText::from(&text));
                let card = Card::new(GREEN, Some(joined.uuid), vec![section], Vec::new());
                actions.extend(self.post_card(channel, card));
            }
            self.answer_in_game(Some(Chat::Guild), text);
        }
        actions
    }

    // The bridge can miss the rejoin of a member who left, and the days before the leave do not count
    // after it. So the date goes, until the join line or the guild data brings a new one.
    pub(super) fn join_dates_outside(&mut self) -> Option<Action> {
        let outside: Vec<PlayerUuid> = (self.join_dates.by_uuid.keys().copied())
            .filter(|uuid| self.surely_left(*uuid))
            .collect();
        if outside.is_empty() {
            return None;
        }
        for uuid in outside {
            self.join_dates.by_uuid.remove(&uuid);
        }
        Some(self.join_dates.save())
    }

    // A rejoin brings a new join date, and the guild data corrects the time of a join line.
    pub(super) fn joined_on(&mut self, uuid: PlayerUuid, joined: SystemTime) -> Vec<Action> {
        if !self.join_dates.set_joined(uuid, joined) {
            return vec![];
        }
        vec![self.join_dates.save()]
    }
}
