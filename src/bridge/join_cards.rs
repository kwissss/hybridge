use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::{GREEN, RED, YELLOW};
use super::commands;
use super::commands::skyblock::levels_line;
use super::discord_text::OutsideText;
use super::lookups::{Asking, Profile, Question};
use super::posts::Owner;
use super::waitlist::waiting;
use super::{Action, Button, Card, Core, Mark, MessageRef, PlayerUuid, Post, PostTag};

// Hypixel tells the player that the guild has 5 minutes to accept, and tells the guild nothing
// when the request expires.
const REQUEST_TIME: Duration = Duration::from_secs(5 * 60);
const ACCEPT: &str = "join-accept:";

// The player of the request that the Accept button accepts.
pub(super) fn accept_button(id: &str) -> Option<&str> {
    id.strip_prefix(ACCEPT)
}

// What the bridge found out about a join request before its SkyBlock level.
pub struct JoinCheck {
    // None when Mojang could not name the player.
    pub uuid: Option<PlayerUuid>,
    // The reason of a ban, or why the bans could not be checked.
    pub ban: Result<Option<String>, String>,
    // Why auto-accept did not take the player.
    pub note: String,
}

impl JoinCheck {
    pub fn unbanned(uuid: PlayerUuid, note: impl Into<String>) -> Self {
        Self {
            uuid: Some(uuid),
            ban: Ok(None),
            note: note.into(),
        }
    }
}

// What the card shows of the player's best profile.
pub struct Progress {
    pub level: u64,
    // The skill average, Catacombs, and the slayers.
    levels: String,
}

impl Progress {
    pub(super) fn of(profile: &Profile) -> Self {
        Self {
            level: profile.best_level,
            levels: levels_line(&profile.best_member),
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
    uuid: Option<PlayerUuid>,
    // The sections after the header.
    facts: Vec<String>,
    until: Instant,
    tag: PostTag,
    // Discord names the message after the post.
    message: Option<MessageRef>,
}

#[derive(Default)]
pub struct JoinCards {
    posted: Vec<Posted>,
    // The progress for a card, with the player's name.
    pub(super) asking: Asking<(String, JoinCheck)>,
}

fn ended_card(posted: &Posted, end: End, joined: &str) -> Card {
    let player = OutsideText::from(&posted.player);
    let (header, color) = match end {
        End::Joined => (
            format!("## {joined} Join request\n**{player}** joined the guild."),
            GREEN,
        ),
        End::Expired => (
            format!("## ⌛ Join request\nThe request from **{player}** expired."),
            RED,
        ),
    };
    let mut sections = vec![header];
    sections.extend(posted.facts.iter().cloned());
    Card::in_depth(color, posted.uuid, sections, Vec::new())
}

fn edit(posted: &Posted, message: MessageRef, end: End, joined: &str) -> Action {
    Action::EditMessage {
        message,
        card: ended_card(posted, end, joined),
        enabled: false,
    }
}

impl Core {
    // Officers see join requests where they talk, or else where alerts go. Without the progress, the
    // card waits for one lookup, unless lookups are not configured.
    pub(super) fn join_request(
        &mut self,
        player: &str,
        check: JoinCheck,
        progress: Option<Result<Progress, String>>,
        now: Instant,
    ) -> Vec<Action> {
        let channel = self.access().officer_or_log_channel();
        let Some(channel) = channel.filter(|_| commands::valid_player_name(player)) else {
            return vec![];
        };
        if let (None, Some(uuid)) = (&progress, check.uuid)
            && self.settings.lookups()
        {
            self.join_cards.asking.push(uuid, (player.into(), check));
            return self.ask_hypixel(Question::Profile(uuid), now);
        }
        let uuid = check.uuid;
        let mut facts = vec![self.request_facts(uuid, &check.ban, progress)];
        facts.extend(uuid.and_then(|uuid| self.history(uuid)));
        if !check.note.is_empty() {
            facts.push(check.note);
        }
        let mut sections = vec![format!(
            "## {} Join request\n**{}** wants to join the guild.",
            self.mark(Mark::JoinRequest),
            OutsideText::from(player)
        )];
        sections.extend(facts.iter().cloned());
        let buttons = matches!(check.ban, Ok(None) | Err(_))
            .then(|| Button {
                id: format!("{ACCEPT}{player}"),
                label: "Accept",
                danger: false,
                emoji: None,
                disabled: false,
            })
            .into_iter()
            .collect();
        let card = Card::in_depth(YELLOW, uuid, sections, buttons);
        let (tag, post) = self
            .posts
            .post(Owner::JoinCard, Post::Card { channel, card });
        self.join_cards.posted.push(Posted {
            player: player.into(),
            uuid,
            facts,
            until: now + REQUEST_TIME,
            tag,
            message: None,
        });
        vec![post]
    }

    fn request_facts(
        &self,
        uuid: Option<PlayerUuid>,
        ban: &Result<Option<String>, String>,
        progress: Option<Result<Progress, String>>,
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
        let level_mark = self.mark(Mark::SkyBlockLevel);
        match progress {
            Some(Ok(Progress { level, levels })) => {
                lines.push(format!("{level_mark} SkyBlock level {level}."));
                lines.push(levels);
            }
            Some(Err(text)) => {
                lines.push(format!(
                    "{level_mark} Couldn't check the SkyBlock level. {}",
                    OutsideText::from(&text)
                ));
            }
            None => {}
        }
        if self.waitlist_open() {
            let queue = self.queued_members().len();
            lines.push(match uuid.and_then(|uuid| self.queue_place(uuid)) {
                Some(place) => format!("⏳ Number {place} on the waitlist."),
                None if queue > 0 => format!("⏳ Not on the waitlist, and {}", waiting(queue)),
                None if self.offers_hold_slots() => {
                    "⏳ Not on the waitlist. Offers hold the free slots.".into()
                }
                None => "⏳ Not on the waitlist.".into(),
            });
        }
        lines.join("\n")
    }

    pub(super) fn join_card_posted(&mut self, tag: PostTag, message: Option<MessageRef>) {
        let posted = &mut self.join_cards.posted;
        match message {
            Some(message) => {
                if let Some(card) = posted.iter_mut().find(|card| card.tag == tag) {
                    card.message = Some(message);
                }
            }
            None => posted.retain(|card| card.tag != tag),
        }
    }

    pub(super) fn join_cards_deleted(&mut self, messages: &[NonZeroU64]) {
        self.join_cards.posted.retain(|card| {
            card.message
                .is_none_or(|message| !messages.contains(&message.message))
        });
    }

    pub(super) fn join_request_joined(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        self.end_join_requests(End::Joined, |card| card.uuid == Some(uuid))
    }

    pub(super) fn expire_join_requests(&mut self, now: Instant) -> Vec<Action> {
        self.end_join_requests(End::Expired, |card| now >= card.until)
    }

    fn end_join_requests(&mut self, end: End, ends: impl Fn(&Posted) -> bool) -> Vec<Action> {
        let (ended, open) = std::mem::take(&mut self.join_cards.posted)
            .into_iter()
            .partition(ends);
        self.join_cards.posted = open;
        let mut actions = Vec::new();
        let joined = self.mark(Mark::Joined);
        for card in ended {
            match card.message {
                Some(message) => actions.push(edit(&card, message, end, &joined)),
                None => self.posts.ended(card.tag, ended_card(&card, end, &joined)),
            }
        }
        actions
    }
}
