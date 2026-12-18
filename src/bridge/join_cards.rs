use std::time::{Duration, Instant};

use super::commands;
use super::embeds::{GREEN, RED, YELLOW, escaped};
use super::lookups::Purpose;
use super::waitlist::waiting;
use super::{Action, Button, Card, Core, MessageRef};

// Hypixel tells the player that the guild has 5 minutes to accept, and tells the guild nothing
// when the request expires.
const REQUEST_TIME: Duration = Duration::from_secs(5 * 60);

// What the bridge found out about a join request before its SkyBlock level.
pub struct JoinCheck {
    // The reason of a ban, or why the bans could not be checked.
    pub ban: Result<Option<String>, String>,
    // Why auto-accept did not take the player.
    pub note: String,
}

impl JoinCheck {
    pub fn unbanned(note: impl Into<String>) -> Self {
        Self {
            ban: Ok(None),
            note: note.into(),
        }
    }
}

#[derive(Clone, Copy)]
enum End {
    Joined,
    Expired,
}

// A card that changes once the player joins or the request expires.
struct Posted {
    player: String,
    // As the player directory knew it at the request.
    uuid: Option<String>,
    // The sections after the header.
    facts: Vec<String>,
    until: Instant,
    // Discord names the message after the post.
    message: Option<MessageRef>,
    // The request ended before Discord named the message.
    ended: Option<End>,
}

#[derive(Default)]
pub struct JoinCards {
    posted: Vec<Posted>,
}

fn ended_card(posted: &Posted, end: End) -> Card {
    let player = escaped(&posted.player);
    let (header, color) = match end {
        End::Joined => (
            format!("## ✅ Join request\n**{player}** joined the guild."),
            GREEN,
        ),
        End::Expired => (
            format!("## ⌛ Join request\nThe request from **{player}** expired."),
            RED,
        ),
    };
    let mut sections = vec![header];
    sections.extend(posted.facts.iter().cloned());
    Card::new(color, Some(&posted.player), sections, Vec::new())
}

fn edit(posted: &Posted, message: MessageRef, end: End) -> Action {
    Action::EditMessage {
        message,
        card: ended_card(posted, end),
        enabled: false,
    }
}

impl Core {
    // Officers see join requests where they talk, or else where alerts go. Without a level, the
    // card waits for one lookup, unless lookups are not configured.
    pub(super) fn join_request(
        &mut self,
        player: &str,
        check: JoinCheck,
        level: Option<Result<u64, String>>,
        now: Instant,
    ) -> Vec<Action> {
        let channel = self.settings.officer_channel.or(self.settings.log_channel);
        let Some(channel) = channel.filter(|_| commands::valid_player_name(player)) else {
            return vec![];
        };
        if level.is_none() && self.settings.lookups {
            return self.look_up(player.into(), None, Purpose::JoinCard(check), now);
        }
        let mut facts = vec![self.request_facts(player, &check.ban, level)];
        facts.extend(self.history(player));
        if !check.note.is_empty() {
            facts.push(check.note);
        }
        let mut sections = vec![format!(
            "## 📨 Join request\n**{}** wants to join the guild.",
            escaped(player)
        )];
        sections.extend(facts.iter().cloned());
        let buttons = matches!(check.ban, Ok(None) | Err(_))
            .then(|| Button {
                id: format!("join-accept:{player}"),
                label: "Accept",
                danger: false,
            })
            .into_iter()
            .collect();
        let uuid = self.uuid_of(player).map(String::from);
        self.join_cards.posted.push(Posted {
            player: player.into(),
            uuid,
            facts,
            until: now + REQUEST_TIME,
            message: None,
            ended: None,
        });
        vec![Action::PostJoinRequest {
            channel,
            player: player.into(),
            card: Card::new(YELLOW, Some(player), sections, buttons),
        }]
    }

    fn request_facts(
        &self,
        player: &str,
        ban: &Result<Option<String>, String>,
        level: Option<Result<u64, String>>,
    ) -> String {
        let mut lines = vec![match self.link_of_player(player) {
            Some(link) => format!("🔗 Linked to <@{}>.", link.discord),
            None => "🔗 Not linked to a Discord account.".into(),
        }];
        lines.push(match ban {
            Ok(None) => "✅ Not banned.".into(),
            Ok(Some(reason)) => {
                format!("⛔ Banned, so the request has no Accept button. Reason: {reason}")
            }
            Err(text) => format!("⚠️ Hybridge could not check the bans. {text}"),
        });
        match level {
            Some(Ok(level)) => lines.push(format!("📈 SkyBlock level {level}.")),
            Some(Err(text)) => {
                lines.push(format!(
                    "📈 Hybridge could not check the SkyBlock level. {text}"
                ));
            }
            None => {}
        }
        if self.waitlist_open() {
            let queue = self.waitlist.queue.len();
            lines.push(match self.queue_place(player) {
                Some(place) => format!("⏳ Number {place} on the waitlist."),
                None if queue > 0 => format!("⏳ Not on the waitlist, and {}", waiting(queue)),
                None if !self.waitlist.offers.is_empty() => {
                    "⏳ Not on the waitlist, and waitlist offers hold the free slots.".into()
                }
                None => "⏳ Not on the waitlist.".into(),
            });
        }
        lines.join("\n")
    }

    pub(super) fn join_request_posted(
        &mut self,
        player: &str,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let posted = &mut self.join_cards.posted;
        let Some(index) = posted
            .iter()
            .position(|card| card.message.is_none() && card.player == player)
        else {
            return vec![];
        };
        let Some(message) = message else {
            posted.remove(index);
            return vec![];
        };
        match posted[index].ended {
            Some(end) => vec![edit(&posted.remove(index), message, end)],
            None => {
                posted[index].message = Some(message);
                vec![]
            }
        }
    }

    pub(super) fn join_request_joined(&mut self, uuid: &str) -> Vec<Action> {
        self.end_join_requests(End::Joined, |card| card.uuid.as_deref() == Some(uuid))
    }

    pub(super) fn expire_join_requests(&mut self, now: Instant) -> Vec<Action> {
        self.end_join_requests(End::Expired, |card| now >= card.until)
    }

    fn end_join_requests(&mut self, end: End, ends: impl Fn(&Posted) -> bool) -> Vec<Action> {
        let mut actions = Vec::new();
        self.join_cards.posted.retain_mut(|card| {
            if card.ended.is_some() || !ends(card) {
                return true;
            }
            match card.message {
                Some(message) => {
                    actions.push(edit(card, message, end));
                    false
                }
                None => {
                    card.ended = Some(end);
                    true
                }
            }
        });
        actions
    }
}
