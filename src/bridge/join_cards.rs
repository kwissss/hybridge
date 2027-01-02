use std::fmt::Display;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::{GREEN, RED, YELLOW};
use super::commands::{ModerationCommand, invite};
use super::directory::{Player, Unknown};
use super::discord_text::OutsideText;
use super::editable_post::EditablePost;
use super::guild_commands::Outcome;
use super::join_card_facts::{Denial, Facts};
use super::join_checks::{FoundColeweight, FoundLevel, Wanted};
use super::joining::JoinFinding;
use super::officer_actions::{Asker, OfficerAction};
use super::officer_replies::Reply;
use super::posts::Owner;
use super::ranked_name::RankedName;
use super::{
    Action, Button, ButtonKind, Card, Core, Mark, MessageRef, PlayerUuid, Post, PostTag, Press,
    commands,
};

// Hypixel tells the player that the guild has 5 minutes to accept, and tells the guild nothing
// when the request expires.
const REQUEST_TIME: Duration = Duration::from_secs(5 * 60);
const INVITE_BUTTON_TIME: Duration = Duration::from_secs(24 * 3600);
const ACCEPT: &str = "join-accept:";
pub(super) const DENY: &str = "join-deny:";
const INVITE: &str = "join-invite:";

// The player of the request that the Accept button accepts.
pub(super) fn accept_button(id: &str) -> Option<&str> {
    id.strip_prefix(ACCEPT)
}

// The player whom the Invite button of an expired request invites.
pub(super) fn invite_button(id: &str) -> Option<&str> {
    id.strip_prefix(INVITE)
}

fn button(prefix: &str, label: &'static str, kind: ButtonKind, player: &str) -> Button {
    Button {
        id: format!("{prefix}{player}"),
        label,
        kind,
        emoji: None,
        disabled: false,
    }
}

// The bridge sends no request to the site.
pub(super) fn skycrypt_button(player: &str) -> Button {
    let address = format!("https://sky.shiiyu.moe/stats/{player}");
    Button::link("SkyCrypt", address)
}

pub(super) fn joined_heading(player: impl Display) -> String {
    format!("### {player} joined the guild")
}

pub(super) fn denied_heading(player: impl Display) -> String {
    format!("### {player}'s request was denied")
}

// What the bridge found out about a join request before its SkyBlock level and Coleweight.
pub struct JoinCheck {
    // None when Mojang could not name the player.
    pub uuid: Option<PlayerUuid>,
    // The reason of a ban, or why the bans could not be checked.
    pub ban: Result<Option<String>, String>,
    // Another player, who is banned and used the same Discord account.
    pub same_account: Option<PlayerUuid>,
    // Why auto-accept did not take the player, when the card does not show it.
    pub not_taken: Option<&'static str>,
}

impl JoinCheck {
    pub fn unbanned(uuid: PlayerUuid) -> Self {
        Self {
            uuid: Some(uuid),
            ban: Ok(None),
            same_account: None,
            not_taken: None,
        }
    }
}

#[derive(Clone, Copy)]
enum Shown {
    Open,
    Joined,
    Expired,
    // Expired, with the Invite button.
    Invitable,
    Denied(Denial),
}

// Where the request of a card that can still change stands.
#[derive(Clone, Copy)]
pub(super) enum Stage {
    Open,
    // The card has the Invite button.
    Expired,
    // Only a join changes it, until the request would have expired.
    Denied(Denial),
}

// A card that changes with a late answer, once the player joins or the request expires, and
// again when its Invite button goes away.
pub(super) struct Posted {
    pub(super) player: RankedName,
    pub(super) uuid: Option<PlayerUuid>,
    facts: Facts,
    // A ban rules the Accept button out, also once the ban ends.
    accept: bool,
    // The end of the request, and then of the Invite button.
    pub(super) until: Instant,
    pub(super) stage: Stage,
    // The card gets the Invite button once the request expires. A ban that the card shows or a
    // newer request from the player rules it out.
    invitable: bool,
    // The presses of the Invite button, by interaction ID, whose sent invite ends the button.
    invites: Vec<NonZeroU64>,
    pub(super) post: EditablePost,
}

// The card that a press belongs to.
pub(super) enum Pressed<'a> {
    Posted(&'a Posted),
    Ended,
    // From before a restart, and denied after it.
    Denied(Denial),
    // From before a restart.
    Unknown,
}

#[derive(Default)]
pub struct JoinCards {
    posted: Vec<Posted>,
    ended: Vec<MessageRef>,
    denied: Vec<(MessageRef, Denial)>,
    // The cards that ended before Discord named their message, with the name of their player.
    ending: Vec<(PostTag, String)>,
}

impl JoinCards {
    // The button has only the name, and a player can have several cards.
    pub(super) fn pressed(&self, message: Option<MessageRef>, player: &str) -> Pressed<'_> {
        if let Some(message) = message {
            if let Some(card) =
                (self.posted.iter()).find(|card| card.post.message() == Some(message))
            {
                return Pressed::Posted(card);
            }
            if self.ended.contains(&message) {
                return Pressed::Ended;
            }
            if let Some((_, denial)) = self.denied.iter().find(|(denied, _)| *denied == message) {
                return Pressed::Denied(*denial);
            }
        }
        let unnamed = (self.posted.iter())
            .filter(|card| card.post.message().is_none() && card.player.name == player)
            .max_by_key(|card| card.post.tag());
        let ending = (self.ending.iter())
            .filter(|(_, name)| name == player)
            .map(|(tag, _)| *tag)
            .max();
        match unnamed {
            Some(card) if card.post.tag() > ending => Pressed::Posted(card),
            _ if ending.is_some() => Pressed::Ended,
            _ => Pressed::Unknown,
        }
    }

    pub(super) fn ended_named(&mut self, tag: PostTag, message: Option<MessageRef>) {
        let waiting = self.ending.len();
        self.ending.retain(|(ending, _)| *ending != tag);
        if self.ending.len() < waiting {
            self.ended.extend(message);
        }
    }

    pub(super) fn remember_ended(&mut self, message: MessageRef) {
        self.ended.push(message);
    }

    pub(super) fn remember_denied(&mut self, message: MessageRef, denial: Denial) {
        self.denied.push((message, denial));
    }
}

impl Core {
    fn join_card(&self, posted: &Posted, shown: Shown) -> Card {
        let player = &posted.player;
        let button = |prefix, label, kind| self::button(prefix, label, kind, &player.name);
        let (heading, color, mut buttons, denial) = match shown {
            Shown::Open => {
                let accept = posted
                    .accept
                    .then(|| button(ACCEPT, "Accept", ButtonKind::Green));
                let deny = button(DENY, "Deny", ButtonKind::Red);
                (
                    format!("### {player} wants to join the guild"),
                    YELLOW,
                    accept.into_iter().chain([deny]).collect(),
                    None,
                )
            }
            Shown::Joined => (joined_heading(player), GREEN, vec![], None),
            Shown::Denied(denial) => (denied_heading(player), RED, vec![], Some(denial)),
            Shown::Expired | Shown::Invitable => (
                format!("### The request from {player} expired"),
                RED,
                match shown {
                    Shown::Invitable => vec![button(INVITE, "Invite", ButtonKind::Grey)],
                    _ => vec![],
                },
                None,
            ),
        };
        buttons.push(skycrypt_button(&player.name));
        let open = matches!(shown, Shown::Open);
        let sections = posted.facts.sections(heading, open, denial);
        Card::in_depth(color, posted.uuid, sections, buttons)
    }

    // Officers see join requests where they talk, or else where alerts go.
    fn join_card_channel(&self, player: &str) -> Option<NonZeroU64> {
        let channel = self.access().officer_or_log_channel();
        channel.filter(|_| commands::valid_player_name(player))
    }

    // The card waits for the SkyBlock level and the Coleweight until this time at the latest.
    pub(super) fn join_request(
        &mut self,
        player: RankedName,
        check: JoinCheck,
        until: Instant,
        now: Instant,
    ) -> Vec<Action> {
        match check.uuid {
            Some(uuid) if self.join_card_channel(&player.name).is_some() => {
                self.join_card_checks(player, uuid, check, until, now)
            }
            _ => vec![],
        }
    }

    // The card gets the UUID, and with a ban also the ban and the current link. The rest stays as it
    // was at the request.
    pub(super) fn join_card_found(
        &mut self,
        tag: PostTag,
        requested: Instant,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        if !(self.join_cards.posted.iter()).any(|card| card.post.has_tag(tag)) {
            return vec![];
        }
        let uuid = match found {
            Ok(Player { uuid, .. }) => uuid,
            // The next lookup of the name can still find the player.
            Err(unknown) => {
                let card = JoinFinding::Card(tag, requested);
                self.joining.finding.push(&unknown.name, card);
                return vec![];
            }
        };
        // The cards of one name get the UUID in the order of their requests.
        let mut actions = self.requested_again(uuid);
        for card in &mut self.join_cards.posted {
            if card.post.has_tag(tag) {
                card.uuid = Some(uuid);
            }
        }
        // announce gives the name to the guild notification of a join before it gives it to the card,
        // so a join that waited for the same name is on record here.
        // A lookup of the UUID can come first, and then the join ends the card by its UUID.
        if self.joined_since(uuid, requested) || self.listed_since(uuid, requested) {
            actions.extend(self.end_join_requests(Shown::Joined, |_, card| card.post.has_tag(tag)));
        }
        actions.extend(self.ban_on_join_cards(uuid));
        actions
    }

    // An expired card is left to expire_join_requests, which takes its Invite button.
    pub(super) fn ban_on_join_cards(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        let Some(ban) = self.bans.of(uuid) else {
            return vec![];
        };
        let reason = ban.reason.clone();
        self.edit_join_cards(|core, card| {
            let changes = card.uuid == Some(uuid)
                && !matches!(card.stage, Stage::Expired)
                && card.facts.banned(core, uuid, &reason);
            if changes {
                card.accept = false;
                card.invitable = false;
            }
            changes
        })
    }

    pub(super) fn post_join_card(
        &mut self,
        player: RankedName,
        mut check: JoinCheck,
        level: Wanted<FoundLevel>,
        coleweight: Wanted<FoundColeweight>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(channel) = self.join_card_channel(&player.name) else {
            return vec![];
        };
        let uuid = check.uuid;
        // An officer can ban the player while the card waits for its lookups.
        if let Some(ban) = uuid.and_then(|uuid| self.bans.of(uuid)) {
            check.ban = Ok(Some(ban.reason.clone()));
        }
        let accept = !matches!(check.ban, Ok(Some(_)));
        let below = self.below_the_facts(&check, &player.name);
        let facts = self.join_facts(uuid, &check.ban, level, coleweight, below);
        let mut actions = uuid.map_or_else(Vec::new, |uuid| self.requested_again(uuid));
        let mut posted = Posted {
            player,
            uuid,
            facts,
            accept,
            until: now + REQUEST_TIME,
            stage: Stage::Open,
            invitable: accept,
            invites: Vec::new(),
            post: EditablePost::new(PostTag::default()),
        };
        let card = self.join_card(&posted, Shown::Open);
        let (tag, post) = self
            .posts
            .post(Owner::JoinCard, Post::Card { channel, card });
        posted.post = EditablePost::new(tag);
        self.join_cards.posted.push(posted);
        actions.push(post);
        actions
    }

    // What needs more attention than the facts, with a line for each part.
    fn below_the_facts(&self, check: &JoinCheck, player: &str) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(banned) = &check.same_account {
            let mark = self.mark(Mark::Banned);
            let banned = self.shown_name(banned);
            lines.push(format!(
                "{mark} **{banned}** is banned and used the same Discord account."
            ));
        }
        lines.extend(check.uuid.and_then(|uuid| self.history(uuid, player)));
        lines.extend(self.waitlist_line(check.uuid, player));
        if let Some(why) = check.not_taken {
            let mark = self.mark(Mark::Warning);
            let player = OutsideText::from(player);
            lines.push(format!(
                "{mark} Hybridge didn't accept {player} automatically, because it {why}."
            ));
        }
        lines
    }

    pub(super) fn late_join_level(&mut self, uuid: PlayerUuid, level: &FoundLevel) -> Vec<Action> {
        self.edit_join_cards(|core, card| {
            card.uuid == Some(uuid) && card.facts.late_level(core, level)
        })
    }

    pub(super) fn late_join_coleweight(
        &mut self,
        uuid: PlayerUuid,
        read: &FoundColeweight,
    ) -> Vec<Action> {
        self.edit_join_cards(|core, card| {
            card.uuid == Some(uuid) && card.facts.late_coleweight(core, read)
        })
    }

    pub(super) fn edit_join_cards(
        &mut self,
        change: impl Fn(&Self, &mut Posted) -> bool,
    ) -> Vec<Action> {
        let mut posted = std::mem::take(&mut self.join_cards.posted);
        let mut actions = Vec::new();
        for card in &mut posted {
            if !change(self, card) {
                continue;
            }
            let shown = match card.stage {
                Stage::Open => Shown::Open,
                Stage::Expired => Shown::Invitable,
                Stage::Denied(denial) => Shown::Denied(denial),
            };
            actions.extend(card.post.edit(self.join_card(card, shown)));
        }
        self.join_cards.posted = posted;
        actions
    }

    pub(super) fn join_card_posted(
        &mut self,
        tag: PostTag,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let Some(message) = message else {
            let posted = &mut self.join_cards.posted;
            posted.retain(|card| !card.post.has_tag(tag));
            return vec![];
        };
        // The edit draws the card again, because Mojang can name the player after the card that
        // came too early.
        self.edit_join_cards(|_, card| card.post.has_tag(tag) && card.post.named(message).is_some())
    }

    pub(super) fn join_cards_deleted(&mut self, messages: &[NonZeroU64]) {
        let posted = &mut self.join_cards.posted;
        posted.retain(|card| !card.post.is_one_of(messages));
    }

    pub(super) fn join_request_joined(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        self.drop_join_checks(uuid);
        self.end_join_requests(Shown::Joined, |_, card| card.uuid == Some(uuid))
    }

    // Only the newest card of a player offers an invite.
    fn requested_again(&mut self, uuid: PlayerUuid) -> Vec<Action> {
        for card in &mut self.join_cards.posted {
            card.invitable &= card.uuid != Some(uuid);
        }
        self.end_join_requests(Shown::Expired, |_, card| {
            matches!(card.stage, Stage::Expired) && !card.invitable
        })
    }

    pub(super) fn expire_join_requests(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.end_join_requests(Shown::Expired, |core, card| {
            let banned = card.uuid.is_some_and(|uuid| core.bans.of(uuid).is_some());
            match card.stage {
                Stage::Expired => banned || now >= card.until,
                Stage::Open => now >= card.until && (banned || !card.invitable),
                Stage::Denied(_) => false,
            }
        });
        self.end_denied_requests(now);
        actions.extend(self.edit_join_cards(|_, card| {
            let expires = matches!(card.stage, Stage::Open) && now >= card.until;
            if expires {
                card.stage = Stage::Expired;
                card.until += INVITE_BUTTON_TIME;
            }
            expires
        }));
        actions
    }

    // The message already shows the denial, unless Discord has not named it yet.
    fn end_denied_requests(&mut self, now: Instant) {
        let (over, kept) = std::mem::take(&mut self.join_cards.posted)
            .into_iter()
            .partition(|card| matches!(card.stage, Stage::Denied(_)) && now >= card.until);
        self.join_cards.posted = kept;
        for card in over {
            if let Stage::Denied(denial) = card.stage {
                self.end_join_card(card, Shown::Denied(denial));
            }
        }
    }

    // The button is on a message that the officers share, so it runs /invite as whoever presses.
    pub(super) fn join_invite_pressed(
        &mut self,
        press: Press,
        player: String,
        now: Instant,
    ) -> Vec<Action> {
        let on =
            |card: &&mut Posted| press.message.is_some() && card.post.message() == press.message;
        if let Some(card) = self.join_cards.posted.iter_mut().find(on) {
            card.invites.push(press.interaction.id);
        }
        let invite = ModerationCommand {
            definition: &invite::INVITE,
            arguments: vec![player],
            player: None,
            asker: Asker::command(press.user, press.name, press.roles),
            reply: Reply::New(press.interaction),
            names: None,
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
        self.end_join_requests(Shown::Expired, |_, card| card.invites.contains(&pressed))
    }

    fn end_join_requests(
        &mut self,
        shown: Shown,
        ends: impl Fn(&Self, &Posted) -> bool,
    ) -> Vec<Action> {
        let (ended, open) = std::mem::take(&mut self.join_cards.posted)
            .into_iter()
            .partition(|card| ends(self, card));
        self.join_cards.posted = open;
        let mut actions = Vec::new();
        for card in ended {
            actions.extend(self.end_join_card(card, shown));
        }
        actions
    }

    fn end_join_card(&mut self, card: Posted, shown: Shown) -> Option<Action> {
        let last = self.join_card(&card, shown);
        let cards = &mut self.join_cards;
        match (card.post.message(), card.post.tag()) {
            (Some(message), _) => cards.ended.push(message),
            (None, Some(tag)) => cards.ending.push((tag, card.player.name)),
            (None, None) => {}
        }
        card.post.end(last, &mut self.posts)
    }
}
