use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::RED;
use super::chat_line::Notification;
use super::directory::Player;
use super::discord_text::OutsideText;
use super::shown_name::ShownName;
use super::{Action, Card, Core, Link, Part, PlayerUuid};

// A game mute of a player, as the store keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mute {
    pub uuid: PlayerUuid,
    pub left: Duration,
    // The Discord accounts that were linked to the player while the mute ran. An unlink keeps them.
    pub accounts: BTreeSet<NonZeroU64>,
}

struct Running {
    until: Instant,
    accounts: BTreeSet<NonZeroU64>,
}

#[derive(Default)]
pub struct Mutes {
    // By UUID. An ended mute can still be here.
    running: HashMap<PlayerUuid, Running>,
    // As the store held them at start, until the first event gives a time.
    pending: Vec<Mute>,
    // A link during a mute added an account.
    unsaved: bool,
    // When each Discord member last got the reply that a mute or a ban kept a message out.
    replied: HashMap<NonZeroU64, Instant>,
}

// A limit against noise in the channel: a muted or banned member who keeps typing gets one reply
// in this time, and the error mark on each message.
const REPLY_EVERY: Duration = Duration::from_secs(600);

impl Mutes {
    pub fn new(pending: Vec<Mute>) -> Self {
        Self {
            pending,
            ..Self::default()
        }
    }

    pub(super) fn uuids(&self) -> impl Iterator<Item = PlayerUuid> {
        self.running.keys().copied()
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
        for mute in std::mem::take(&mut self.mutes.pending) {
            let running = Running {
                until: now + mute.left,
                accounts: mute.accounts,
            };
            self.mutes.running.insert(mute.uuid, running);
        }
        // The links are saved before the mutes, so a crash can leave an account out of its mute.
        for link in self.links.all().to_vec() {
            self.linked_during_mute(&link);
        }
    }

    // A player mute in guild chat holds for their linked Discord account too, from the time of
    // the line. A player whom the player directory found no UUID for changes nothing.
    pub(super) fn mute_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: Option<&Player>,
        links: &[Link],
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
                let mut accounts = match self.mutes.running.remove(uuid) {
                    Some(old) if at < old.until => old.accounts,
                    _ => BTreeSet::new(),
                };
                let links = links.iter().chain(self.links.all());
                accounts.extend(
                    links
                        .filter(|link| link.uuid == *uuid)
                        .map(|link| link.discord),
                );
                let running = Running { until, accounts };
                self.mutes.running.insert(*uuid, running);
            }
            None if self.mutes.running.remove(uuid).is_none() => return vec![],
            None => {}
        }
        vec![self.save_mutes(now)]
    }

    pub(super) fn linked_during_mute(&mut self, link: &Link) {
        if let Some(mute) = self.mutes.running.get_mut(&link.uuid) {
            self.mutes.unsaved |= mute.accounts.insert(link.discord);
        }
    }

    pub(super) fn save_linked_mutes(&mut self, now: Instant) -> Option<Action> {
        self.mutes.unsaved.then(|| self.save_mutes(now))
    }

    // The time left on the mute that counts for a Discord member: the one of their linked player,
    // or else the last one to end of those that hold for their account.
    pub(super) fn muted_for(
        &self,
        member: NonZeroU64,
        now: Instant,
    ) -> Option<(ShownName, Duration)> {
        let linked = self.links.of_discord(member).map(|link| link.uuid);
        let (uuid, mute) = (self.mutes.running.iter())
            .filter(|(uuid, mute)| {
                now < mute.until && (Some(**uuid) == linked || mute.accounts.contains(&member))
            })
            .max_by_key(|(uuid, mute)| (Some(**uuid) == linked, mute.until, **uuid))?;
        Some((self.shown_name(uuid), mute.until - now))
    }

    pub(super) fn mute_reply_due(&mut self, member: NonZeroU64, now: Instant) -> bool {
        let replied = &mut self.mutes.replied;
        replied.retain(|_, at| now.saturating_duration_since(*at) < REPLY_EVERY);
        match replied.entry(member) {
            Entry::Occupied(_) => false,
            Entry::Vacant(entry) => {
                entry.insert(now);
                true
            }
        }
    }

    pub(super) fn muted_reply(name: &ShownName, display: &OutsideText, left_for: Duration) -> Card {
        let text = format!(
            "{display}, {name} is muted in guild chat for {} more, so this message didn't reach the game.",
            left(left_for)
        );
        Card::new(RED, None, vec![text], Vec::new())
    }

    pub(super) fn save_mutes(&mut self, now: Instant) -> Action {
        self.mutes.unsaved = false;
        self.mutes.running.retain(|_, mute| now < mute.until);
        let mut mutes: Vec<Mute> = (self.mutes.running.iter())
            .map(|(uuid, mute)| Mute {
                uuid: *uuid,
                left: mute.until - now,
                accounts: mute.accounts.clone(),
            })
            .collect();
        mutes.sort_by_key(|mute| mute.uuid);
        Action::Save(Part::Mutes(mutes))
    }
}
