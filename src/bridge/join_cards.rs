use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::{GREEN, RED, YELLOW};
use super::commands;
use super::commands::skyblock::levels_line;
use super::commands::{ModerationCommand, guild};
use super::discord_text::OutsideText;
use super::lookups::{Asking, Profile, Question};
use super::officer_actions::{Asker, OfficerAction};
use super::officer_replies::Reply;
use super::posts::Owner;
use super::runner::Outcome;
use super::waitlist::waiting;
use super::{Action, Button, Card, Core, Mark, MessageRef, PlayerUuid, Post, PostTag, Press};

// Hypixel tells the player that the guild has 5 minutes to accept, and tells the guild nothing
// when the request expires.
const REQUEST_TIME: Duration = Duration::from_secs(5 * 60);
const INVITE_BUTTON_TIME: Duration = Duration::from_secs(24 * 3600);
const ACCEPT: &str = "join-accept:";
const INVITE: &str = "join-invite:";

// The player of the request that the Accept button accepts.
pub(super) fn accept_button(id: &str) -> Option<&str> {
    id.strip_prefix(ACCEPT)
}

// The player whom the Invite button of an expired request invites.
pub(super) fn invite_button(id: &str) -> Option<&str> {
    id.strip_prefix(INVITE)
}

fn button(prefix: &str, label: &'static str, player: &str) -> Button {
    Button {
        id: format!("{prefix}{player}"),
        label,
        danger: false,
        emoji: None,
        disabled: false,
    }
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
    // Expired, with the Invite button.
    Invitable,
}

// A card that changes once the player joins or the request expires, and again when its Invite
// button goes away.
struct Posted {
    player: String,
    uuid: Option<PlayerUuid>,
    // The sections after the header.
    facts: Vec<String>,
    // The end of the request, and then of the Invite button.
    until: Instant,
    // The request expired, and the card has the Invite button.
    expired: bool,
    // The card gets the Invite button once the request expires. A ban at the time of the request
    // or a newer request from the player rules it out.
    invitable: bool,
    // The presses of the Invite button, by interaction ID, whose sent invite ends the button.
    invites: Vec<NonZeroU64>,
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
        End::Expired | End::Invitable => (
            format!("## ⌛ Join request\nThe request from **{player}** expired."),
            RED,
        ),
    };
    let mut sections = vec![header];
    sections.extend(posted.facts.iter().cloned());
    let buttons = matches!(end, End::Invitable)
        .then(|| button(INVITE, "Invite", &posted.player))
        .into_iter()
        .collect();
    Card::in_depth(color, posted.uuid, sections, buttons)
}

fn edit(posted: &Posted, message: MessageRef, end: End, joined: &str) -> Action {
    Action::EditMessage {
        message,
        card: ended_card(posted, end, joined),
        enabled: matches!(end, End::Invitable),
        pings: Vec::new(),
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
        let invitable = !matches!(check.ban, Ok(Some(_)));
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
        let buttons = invitable
            .then(|| button(ACCEPT, "Accept", player))
            .into_iter()
            .collect();
        let card = Card::in_depth(YELLOW, uuid, sections, buttons);
        let mut actions = uuid.map_or_else(Vec::new, |uuid| self.requested_again(uuid));
        let (tag, post) = self
            .posts
            .post(Owner::JoinCard, Post::Card { channel, card });
        self.join_cards.posted.push(Posted {
            player: player.into(),
            uuid,
            facts,
            until: now + REQUEST_TIME,
            expired: false,
            invitable,
            invites: Vec::new(),
            tag,
            message: None,
        });
        actions.push(post);
        actions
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

    pub(super) fn join_card_posted(
        &mut self,
        tag: PostTag,
        message: Option<MessageRef>,
    ) -> Option<Action> {
        let joined = self.mark(Mark::Joined);
        let posted = &mut self.join_cards.posted;
        let Some(message) = message else {
            posted.retain(|card| card.tag != tag);
            return None;
        };
        let card = posted.iter_mut().find(|card| card.tag == tag)?;
        card.message = Some(message);
        (card.expired).then(|| edit(card, message, End::Invitable, &joined))
    }

    pub(super) fn join_cards_deleted(&mut self, messages: &[NonZeroU64]) {
        self.join_cards.posted.retain(|card| {
            card.message
                .is_none_or(|message| !messages.contains(&message.message))
        });
    }

    pub(super) fn join_request_joined(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        self.end_join_requests(End::Joined, |_, card| card.uuid == Some(uuid))
    }

    // Only the newest card of a player offers an invite.
    fn requested_again(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        for card in &mut self.join_cards.posted {
            card.invitable &= card.uuid != Some(uuid);
        }
        self.end_join_requests(End::Expired, |_, card| card.expired && !card.invitable)
    }

    pub(super) fn expire_join_requests(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.end_join_requests(End::Expired, |core, card| {
            let banned = card.uuid.is_some_and(|uuid| core.bans.of(uuid).is_some());
            match card.expired {
                true => banned || now >= card.until,
                false => now >= card.until && (banned || !card.invitable),
            }
        });
        let joined = self.mark(Mark::Joined);
        for card in &mut self.join_cards.posted {
            if !card.expired && now >= card.until {
                card.expired = true;
                card.until += INVITE_BUTTON_TIME;
                let offer = |message| edit(card, message, End::Invitable, &joined);
                actions.extend(card.message.map(offer));
            }
        }
        actions
    }

    // The button is on a message that the officers share, so it runs /invite as whoever presses.
    pub(super) fn join_invite_pressed(
        &mut self,
        press: Press,
        player: String,
        now: Instant,
    ) -> Vec<Action> {
        let on = |card: &&mut Posted| card.message.is_some() && card.message == press.message;
        if let Some(card) = self.join_cards.posted.iter_mut().find(on) {
            card.invites.push(press.interaction.id);
        }
        let invite = ModerationCommand {
            definition: &guild::INVITE,
            arguments: vec![player],
            asker: Asker::command(press.user, press.name, press.roles),
            reply: Reply::New(press.interaction),
        };
        self.start_officer_action(invite, now)
    }

    // An invite that Hypixel took ends the Invite button that sent it.
    pub(super) fn invited_from_card(
        &mut self,
        action: &OfficerAction,
        outcome: &Outcome,
    ) -> Vec<Action> {
        let pressed = action.reply.as_ref().and_then(Reply::asks);
        let (Some(pressed), Outcome::Answered(_)) = (pressed, outcome) else {
            return vec![];
        };
        self.end_join_requests(End::Expired, |_, card| card.invites.contains(&pressed))
    }

    fn end_join_requests(
        &mut self,
        end: End,
        ends: impl Fn(&Self, &Posted) -> bool,
    ) -> Vec<Action> {
        let (ended, open) = std::mem::take(&mut self.join_cards.posted)
            .into_iter()
            .partition(|card| ends(self, card));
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
