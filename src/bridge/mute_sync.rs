use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::Notification;
use super::embeds::{Embed, RED};
use super::{Action, Core};

#[derive(Default)]
pub struct Mutes {
    // By UUID. A mute from before mutes held the UUID, or of a player whom the directory did
    // not know, goes by lowercase name.
    pub(super) until: HashMap<String, Instant>,
    // As the store held them at start, with the time left, until the first event gives a time.
    pending: Vec<(String, Duration)>,
}

impl Mutes {
    pub fn new(pending: Vec<(String, Duration)>) -> Self {
        Self {
            until: HashMap::new(),
            pending,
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
        for (player, left) in std::mem::take(&mut self.mutes.pending) {
            self.mutes
                .until
                .insert(player.to_ascii_lowercase(), now + left);
        }
    }

    // A player mute in guild chat holds for their linked Discord account too.
    pub(super) fn mute_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        // A player whom the directory does not know goes by name until the next start.
        let key = self
            .uuid_of(player)
            .map_or_else(|| player.to_ascii_lowercase(), String::from);
        match kind {
            Notification::Muted => {
                let Some(length) = text.rsplit_once(" for ").and_then(|(_, rest)| length(rest))
                else {
                    return vec![];
                };
                self.mutes.until.insert(key, now + length);
            }
            Notification::Unmuted => {
                let by_name = self.mutes.until.remove(&player.to_ascii_lowercase());
                if self.mutes.until.remove(&key).or(by_name).is_none() {
                    return vec![];
                }
            }
            _ => return vec![],
        }
        vec![self.save_mutes(now)]
    }

    // The time left on the mute of a Discord member's linked account.
    pub(super) fn muted_for(&self, member: NonZeroU64, now: Instant) -> Option<(String, Duration)> {
        let link = self.links.of_discord(member)?;
        let name = self.link_name(link);
        let until = link
            .uuid
            .as_ref()
            .and_then(|uuid| self.mutes.until.get(uuid))
            .or_else(|| self.mutes.until.get(&name.to_ascii_lowercase()))?;
        (now < *until).then(|| (name.to_string(), *until - now))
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
        Action::SaveMutes(mutes)
    }
}
