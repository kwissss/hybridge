use super::answer_style::{decimals, thousands};
use super::cards::hypixel_read;
use super::commands::skyblock::levels_line;
use super::discord_text::OutsideText;
use super::join_checks::{FoundColeweight, FoundLevel, Wanted};
use super::lookup_answers::needed;
use super::player_api::Profile;
use super::waitlist::waiting;
use super::{Core, Mark, PlayerUuid};

pub(super) const COLEWEIGHT_WAITS: &str = "⛏️ Still looking up the Coleweight.";

pub(super) fn coleweight_line(read: &FoundColeweight) -> String {
    match read {
        Ok(Some(read)) => format!(
            "⛏️ {} Coleweight ({}), place {}.",
            decimals(read.weight),
            OutsideText::from(&read.profile),
            thousands(u64::from(read.place))
        ),
        Ok(None) => "⛏️ No Coleweight, because the SkyBlock API is hidden.".into(),
        Err(text) => format!(
            "⛏️ Couldn't check the Coleweight. {}",
            OutsideText::from(text)
        ),
    }
}

// What the card shows of the player's best profile.
#[derive(Clone)]
pub struct Progress {
    pub level: u64,
    // The skill average, Catacombs, and the slayers.
    levels: String,
}

impl Progress {
    pub(super) fn of(profile: &Profile) -> Self {
        Self {
            level: profile.level,
            levels: levels_line(&profile.member),
        }
    }
}

// The lines about one part of the card.
pub(super) struct Lines {
    text: Option<String>,
    // The answer is still on its way.
    pub(super) waits: bool,
}

impl Lines {
    pub(super) fn found(text: String) -> Self {
        Self {
            text: Some(text),
            waits: false,
        }
    }

    pub(super) fn of<T>(part: Wanted<T>, waiting: String, text: impl FnOnce(T) -> String) -> Self {
        match part {
            Wanted::NotLookedUp => Self {
                text: None,
                waits: false,
            },
            Wanted::ToAsk | Wanted::Asked => Self {
                text: Some(waiting),
                waits: true,
            },
            Wanted::Found(found) => Self::found(text(found)),
        }
    }
}

pub(super) struct Facts {
    // The link and the ban.
    pub(super) first: String,
    pub(super) level: Lines,
    pub(super) coleweight: Lines,
    pub(super) waitlist: Option<String>,
    // The sections after the facts.
    pub(super) rest: Vec<String>,
}

impl Facts {
    // A card that ended does not say that an answer is on its way.
    pub(super) fn sections(&self, ended: bool) -> Vec<String> {
        let mut lines = vec![self.first.as_str()];
        for part in [&self.level, &self.coleweight] {
            lines.extend(part.text.as_deref().filter(|_| !(ended && part.waits)));
        }
        lines.extend(self.waitlist.as_deref());
        let mut sections = vec![lines.join("\n")];
        sections.extend(self.rest.iter().cloned());
        sections
    }
}

impl Core {
    pub(super) fn level_waits(&self) -> String {
        format!(
            "{} Still looking up the SkyBlock level.",
            self.mark(Mark::SkyBlockLevel)
        )
    }

    pub(super) fn level_lines(&self, player: &str, level: &FoundLevel) -> String {
        let mark = self.mark(Mark::SkyBlockLevel);
        let found = (level.as_ref()).map_or_else(|text| Err(text.as_str()), |read| Ok(&read.found));
        let mut lines = match needed(found, player) {
            Ok(Progress { level, levels }) => format!("{mark} SkyBlock level {level}.\n{levels}"),
            Err(text) => format!(
                "{mark} Couldn't check the SkyBlock level. {}",
                OutsideText::from(&text)
            ),
        };
        if let Ok(read) = level {
            let age = hypixel_read(self.wall_time(read.at));
            lines.push_str(&format!("\n-# {age}"));
        }
        lines
    }

    pub(super) fn link_and_ban(
        &self,
        uuid: Option<PlayerUuid>,
        ban: &Result<Option<String>, String>,
    ) -> String {
        let link = self.mark(Mark::Link);
        let mut lines = vec![match uuid.and_then(|uuid| self.link_of_uuid(uuid)) {
            Some(linked) => format!("{link} Linked to <@{}>.", linked.discord),
            None => format!("{link} Not linked to a Discord account."),
        }];
        lines.push(match ban {
            Ok(None) => format!("{} Not banned.", self.mark(Mark::Success)),
            Ok(Some(reason)) => {
                let banned = self.mark(Mark::Banned);
                format!("{banned} Banned: {}", OutsideText::from(reason))
            }
            Err(text) => {
                let warning = self.mark(Mark::Warning);
                format!(
                    "{warning} Couldn't check the bans. {}",
                    OutsideText::from(text)
                )
            }
        });
        lines.join("\n")
    }

    pub(super) fn waitlist_line(&self, uuid: Option<PlayerUuid>) -> Option<String> {
        if !self.waitlist_open() {
            return None;
        }
        let queue = self.queued_members().len();
        Some(match uuid.and_then(|uuid| self.queue_place(uuid)) {
            Some(place) => format!("⏳ Number {place} on the waitlist."),
            None if queue > 0 => format!("⏳ Not on the waitlist, and {}", waiting(queue)),
            None if self.offers_hold_slots() => {
                "⏳ Not on the waitlist. Offers hold the free slots.".into()
            }
            None => "⏳ Not on the waitlist.".into(),
        })
    }
}
