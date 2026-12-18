use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::answer_style::plural;
use super::chat_line::Notification;
use super::directory::Player;
use super::embeds::{escaped, unix};
use super::{Action, Core, Part};

// A leave or a kick of a guild member. The UUID keeps it across name changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Departure {
    pub uuid: String,
    // The name that the member left under.
    pub name: String,
    pub at: SystemTime,
    pub kick: Option<Kick>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kick {
    // An officer on Discord, through /kick or a ban.
    Discord { officer: NonZeroU64, reason: String },
    // A player in the game. Hypixel's kick line shows no reason.
    Game { by: String },
}

// Discord allows 4,000 characters of text in one card, and a reason can be long.
const SHOWN: usize = 5;

impl Core {
    // The kick of an officer on Discord comes from the command, because the line names the
    // bridge account.
    pub(super) fn leave_notification(
        &mut self,
        kind: Notification,
        text: &str,
        player: &str,
        kick: Option<Kick>,
        now: Instant,
    ) -> Vec<Action> {
        let kick = match kind {
            Notification::LeftGuild => None,
            Notification::Kicked => kick.or_else(|| {
                let by = text.split(" was kicked from the guild by ").nth(1)?;
                // The name comes after the rank, if the kicker has one.
                let by = by.trim_end_matches('!').rsplit(' ').next()?;
                Some(Kick::Game { by: by.into() })
            }),
            _ => return vec![],
        };
        let at = self.wall_time(now);
        self.departing.push(player, (at, kick));
        self.find_uuid(player, now)
    }

    // The player is the name as the player directory knows it.
    pub(super) fn departed(
        &mut self,
        player: Player,
        at: SystemTime,
        kick: Option<Kick>,
    ) -> Vec<Action> {
        let Player { uuid, name } = player;
        let departure = Departure {
            uuid,
            name,
            at,
            kick,
        };
        self.departures.push(departure);
        vec![Action::Save(Part::Departures(self.departures.clone()))]
    }

    // The join request looked up the UUID just before, so the player directory knows it.
    pub(super) fn history(&self, player: &str) -> Option<String> {
        let uuid = self.uuid_of(player)?;
        let departures: Vec<&Departure> = self
            .departures
            .iter()
            .filter(|departure| departure.uuid == uuid)
            .collect();
        let earlier = departures.len().saturating_sub(SHOWN);
        let mut lines: Vec<String> = departures[earlier..]
            .iter()
            .map(|departure| {
                let when = format!("on <t:{}:f>", unix(departure.at));
                let name = if departure.name.eq_ignore_ascii_case(player) {
                    String::new()
                } else {
                    format!(" as **{}**", escaped(&departure.name))
                };
                match &departure.kick {
                    None => format!("🚪 Left the guild {when}{name}."),
                    Some(Kick::Game { by }) => format!(
                        "👢 Kicked {when}{name} by **{}** in the game, which shows no reason.",
                        escaped(by)
                    ),
                    Some(Kick::Discord { officer, reason }) => {
                        format!("👢 Kicked {when}{name} by <@{officer}>. Reason: {reason}")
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
