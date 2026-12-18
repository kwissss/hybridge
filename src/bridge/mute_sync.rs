use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::Notification;
use super::directory::{Player, Waiting};
use super::embeds::{Embed, RED};
use super::{Action, Core, Part};

#[derive(Default)]
pub struct Mutes {
    // By UUID.
    pub(super) until: HashMap<String, Instant>,
    // As the store held them at start, with the time left, until the first event gives a time.
    pending: Vec<(String, Duration)>,
    // A game mute until this time, or None for an unmute.
    pub(super) finding: Waiting<Option<Instant>>,
}

impl Mutes {
    pub fn new(pending: Vec<(String, Duration)>) -> Self {
        Self {
            until: HashMap::new(),
            pending,
            finding: Waiting::default(),
        }
    }
}

// Hypixel writes a mute's length as "1h", "30m", or "7d", sometimes as several parts.
pub(super) fn length(text: &str) -> Option<Duration> {
    let mut total = 0;
    for part in text.split_whitespace() {
        let (number, unit) = part.split_at(part.len().checked_sub(1)?);
        let number: u64 = number.parse().ok()?;
        total += number
            * match unit {
                "s" => 1,
                "m" => 60,
                "h" => 3600,
                "d" => 86_400,
                _ => return None,
            };
    }
    (total > 0).then(|| Duration::from_secs(total))
}

fn left(duration: Duration) -> String {
    let minutes = duration.as_secs().div_ceil(60);
    match (minutes / 1440, minutes / 60 % 24, minutes % 60) {
        (0, 0, minutes) => format!("{minutes}m"),
        (0, hours, minutes) => format!("{hours}h {minutes}m"),
        (days, hours, _) => format!("{days}d {hours}h"),
    }
}

impl Core {
    pub(super) fn start_mutes(&mut self, now: Instant) {
        for (uuid, left) in std::mem::take(&mut self.mutes.pending) {
            self.mutes.until.insert(uuid, now + left);
        }
    }

    // A player mute in guild chat holds for their linked Discord account too. A player whom
    // the directory does not know waits for it.
    pub(super) fn mute_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        let until = match kind {
            Notification::Muted => {
                let Some(length) = text.rsplit_once(" for ").and_then(|(_, rest)| length(rest))
                else {
                    return vec![];
                };
                Some(now + length)
            }
            Notification::Unmuted => None,
            _ => return vec![],
        };
        self.mutes.finding.push(player, until);
        self.find_uuid(player, now)
    }

    // None for an unmute.
    pub(super) fn mute_found(
        &mut self,
        player: Option<Player>,
        until: Option<Instant>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(Player { uuid, .. }) = player else {
            return vec![];
        };
        match until {
            Some(until) => {
                self.mutes.until.insert(uuid, until);
            }
            None if self.mutes.until.remove(&uuid).is_none() => return vec![],
            None => {}
        }
        vec![self.save_mutes(now)]
    }

    // The time left on the mute of a Discord member's linked account.
    pub(super) fn muted_for(&self, member: NonZeroU64, now: Instant) -> Option<(String, Duration)> {
        let link = self.links.of_discord(member)?;
        let until = self.mutes.until.get(&link.uuid)?;
        (now < *until).then(|| (self.link_name(link).to_string(), *until - now))
    }

    pub(super) fn muted_notice(name: &str, display: &str, left_for: Duration) -> Embed {
        Embed {
            author: None,
            icon_url: None,
            color: RED,
            description: format!(
                "{display}, {name} is muted in guild chat for {} more, so this message did not reach the game.",
                left(left_for)
            ),
            fields: Vec::new(),
        }
    }

    pub(super) fn save_mutes(&mut self, now: Instant) -> Action {
        self.mutes.until.retain(|_, until| now < *until);
        let mut mutes: Vec<(String, Duration)> = self
            .mutes
            .until
            .iter()
            .map(|(key, until)| (key.clone(), *until - now))
            .collect();
        mutes.sort();
        Action::Save(Part::Mutes(mutes))
    }
}
