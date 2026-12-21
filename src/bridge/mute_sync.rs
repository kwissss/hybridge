use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::RED;
use super::chat_line::Notification;
use super::directory::Player;
use super::discord_text::OutsideText;
use super::shown_name::ShownName;
use super::{Action, Card, Core, Part, PlayerUuid};

#[derive(Default)]
pub struct Mutes {
    // By UUID.
    pub(super) until: HashMap<PlayerUuid, Instant>,
    // As the store held them at start, with the time left, until the first event gives a time.
    pending: Vec<(PlayerUuid, Duration)>,
    // When each Discord member last got the mute notice.
    noticed: HashMap<NonZeroU64, Instant>,
}

// A muted member who keeps typing gets one notice card in this time, and an error reaction on each
// message, so the channel and Discord's rate limits don't take a card for each message.
const NOTICE_EVERY: Duration = Duration::from_secs(600);

impl Mutes {
    pub fn new(pending: Vec<(PlayerUuid, Duration)>) -> Self {
        Self {
            until: HashMap::new(),
            pending,
            noticed: HashMap::new(),
        }
    }
}

// Hypixel writes a mute's length as "1h", "30m", or "7d", sometimes as several parts.
pub(super) fn length(text: &str) -> Option<Duration> {
    let mut total: u64 = 0;
    for part in text.split_whitespace() {
        let (number, unit) = part.split_at_checked(part.len().checked_sub(1)?)?;
        let number: u64 = number.parse().ok()?;
        let seconds = number.checked_mul(match unit {
            "s" => 1,
            "m" => 60,
            "h" => 3600,
            "d" => 86_400,
            _ => return None,
        })?;
        total = total.checked_add(seconds)?;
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

    // A player mute in guild chat holds for their linked Discord account too, from the time of
    // the line. A player whom the player directory found no UUID for changes nothing.
    pub(super) fn mute_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: Option<&Player>,
        at: Instant,
        now: Instant,
    ) -> Vec<Action> {
        let Some(Player { uuid, .. }) = player else {
            return vec![];
        };
        let until = match kind {
            Notification::Muted => {
                let Some(until) = text
                    .rsplit_once(" for ")
                    .and_then(|(_, rest)| length(rest))
                    .and_then(|length| at.checked_add(length))
                else {
                    return vec![];
                };
                Some(until)
            }
            Notification::Unmuted => None,
            _ => return vec![],
        };
        match until {
            Some(until) => {
                self.mutes.until.insert(*uuid, until);
            }
            None if self.mutes.until.remove(uuid).is_none() => return vec![],
            None => {}
        }
        vec![self.save_mutes(now)]
    }

    // The time left on the mute of a Discord member's linked account.
    pub(super) fn muted_for(
        &self,
        member: NonZeroU64,
        now: Instant,
    ) -> Option<(ShownName, Duration)> {
        let link = self.links.of_discord(member)?;
        let until = self.mutes.until.get(&link.uuid)?;
        (now < *until).then(|| (self.link_name(link), *until - now))
    }

    pub(super) fn mute_notice_due(&mut self, member: NonZeroU64, now: Instant) -> bool {
        let noticed = &mut self.mutes.noticed;
        noticed.retain(|_, at| now.saturating_duration_since(*at) < NOTICE_EVERY);
        match noticed.entry(member) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(now);
                true
            }
        }
    }

    pub(super) fn muted_notice(
        name: &ShownName,
        display: &OutsideText,
        left_for: Duration,
    ) -> Card {
        let text = format!(
            "{display}, {name} is muted in guild chat for {} more, so this message didn't reach the game.",
            left(left_for)
        );
        Card::new(RED, None, vec![text], Vec::new())
    }

    pub(super) fn save_mutes(&mut self, now: Instant) -> Action {
        self.mutes.until.retain(|_, until| now < *until);
        let mut mutes: Vec<(PlayerUuid, Duration)> = self
            .mutes
            .until
            .iter()
            .map(|(key, until)| (*key, *until - now))
            .collect();
        mutes.sort();
        Action::Save(Part::Mutes(mutes))
    }
}
