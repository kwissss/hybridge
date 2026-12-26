use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::answer_style::plural;
use super::cards::unix;
use super::chat_line::Notification;
use super::directory::{Player, Waiting};
use super::discord_text::OutsideText;
use super::{Action, Core, Mark, Part, PlayerUuid};

// A leave or a kick of a guild member. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Departure {
    pub uuid: PlayerUuid,
    pub at: SystemTime,
    pub kick: Option<Kick>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kick {
    // An officer on Discord, through /kick or a ban.
    Discord { officer: NonZeroU64, reason: String },
    // A player in the game, by UUID, or None while or when the player directory finds no
    // UUID for the name. Hypixel's kick line shows no reason.
    Game { by: Option<PlayerUuid> },
}

#[derive(Default)]
pub struct Departures {
    list: Vec<Departure>,
    // A saved departure, by UUID and time, waits for the UUID of the kicker in the game.
    pub(super) finding: Waiting<(PlayerUuid, SystemTime)>,
}

impl Departures {
    pub fn new(list: Vec<Departure>) -> Self {
        Self {
            list,
            finding: Waiting::default(),
        }
    }

    pub(super) fn last(&self, uuid: PlayerUuid) -> Option<SystemTime> {
        let of_player = self.list.iter().filter(|departure| departure.uuid == uuid);
        of_player.map(|departure| departure.at).max()
    }

    fn save(&self) -> Action {
        Action::Save(Part::Departures(self.list.clone()))
    }
}

// Discord allows 4,000 characters of text in one card, and a reason can be long.
const SHOWN: usize = 5;

impl Core {
    // The kick of an officer on Discord comes from the command, because the line names the
    // bridge account. A player whom the player directory found no UUID for leaves no departure.
    pub(super) fn leave_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: Option<&Player>,
        kick: Option<Kick>,
        at: SystemTime,
        now: Instant,
    ) -> Vec<Action> {
        let Some(player) = player else {
            return vec![];
        };
        let (kick, kicker) = match (kind, kick) {
            (Notification::LeftGuild, _) => (None, None),
            (Notification::Kicked, Some(kick)) => (Some(kick), None),
            (Notification::Kicked, None) => {
                let kicker = text
                    .split(" was kicked from the guild by ")
                    .nth(1)
                    // The name comes after the rank, if the kicker has one.
                    .and_then(|by| by.trim_end_matches('!').rsplit(' ').next())
                    .map(String::from);
                (Some(Kick::Game { by: None }), kicker)
            }
            _ => return vec![],
        };
        self.guild_data.member_left(player.uuid);
        let mut actions = self.left_found(player.uuid);
        actions.extend(self.level_left(player.uuid));
        actions.extend(self.departed(player.uuid, at, kick, kicker, now));
        actions
    }

    // The departure is saved before the kicker's UUID is found, so a restart keeps it.
    fn departed(
        &mut self,
        uuid: PlayerUuid,
        at: SystemTime,
        mut kick: Option<Kick>,
        kicker: Option<String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Some(kicker) = kicker {
            let by = self.uuid_of(&kicker);
            if by.is_none() {
                self.departures.finding.push(&kicker, (uuid, at));
                actions = self.find_uuid_in_background(&kicker, now);
            }
            kick = Some(Kick::Game { by });
        }
        self.departures.list.push(Departure { uuid, at, kick });
        actions.push(self.departures.save());
        actions
    }

    pub(super) fn kicker_found(
        &mut self,
        uuid: PlayerUuid,
        at: SystemTime,
        by: PlayerUuid,
    ) -> Vec<Action> {
        let Some(departure) = self
            .departures
            .list
            .iter_mut()
            .rfind(|departure| departure.uuid == uuid && departure.at == at)
        else {
            return vec![];
        };
        departure.kick = Some(Kick::Game { by: Some(by) });
        vec![self.departures.save()]
    }

    pub(super) fn kicker_uuids(&self) -> impl Iterator<Item = PlayerUuid> {
        self.departures
            .list
            .iter()
            .filter_map(|departure| match &departure.kick {
                Some(Kick::Game { by }) => *by,
                _ => None,
            })
    }

    pub(super) fn history(&self, uuid: PlayerUuid) -> Option<String> {
        let departures: Vec<&Departure> = self
            .departures
            .list
            .iter()
            .filter(|departure| departure.uuid == uuid)
            .collect();
        let earlier = departures.len().saturating_sub(SHOWN);
        let mut lines: Vec<String> = departures[earlier..]
            .iter()
            .map(|departure| {
                let when = format!("on <t:{}:f>", unix(departure.at));
                let kicked = self.mark(Mark::Kicked);
                match &departure.kick {
                    None => format!("{} Left the guild {when}.", self.mark(Mark::Left)),
                    Some(Kick::Game { by: Some(by) }) => format!(
                        "{kicked} Kicked {when} by **{}** in the game.",
                        self.shown_name(by)
                    ),
                    Some(Kick::Game { by: None }) => {
                        format!("{kicked} Kicked {when} in the game.")
                    }
                    Some(Kick::Discord { officer, reason }) => {
                        format!(
                            "{kicked} Kicked {when} by <@{officer}>. Reason: {}",
                            OutsideText::from(reason)
                        )
                    }
                }
            })
            .collect();
        if earlier > 0 {
            let verb = if earlier == 1 { "is" } else { "are" };
            let earlier = plural(earlier as u64, "earlier departure");
            lines.push(format!("-# {earlier} {verb} not shown."));
        }
        (!lines.is_empty()).then(|| lines.join("\n"))
    }
}
