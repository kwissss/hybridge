use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::{GREEN, RED, YELLOW};
use super::commands::{ModerationCommand, invite};
use super::directory::{Player, Unknown};
use super::discord_text::OutsideText;
use super::editable_post::EditablePost;
use super::guild_commands::Outcome;
use super::join_card_facts::{COLEWEIGHT_WAITS, Facts, Lines, coleweight_line};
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
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    }
}

// What the bridge found out about a join request before its SkyBlock level and Coleweight.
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

#[derive(Clone, Copy)]
enum Shown {
    Open,
    Joined,
    Expired,
    // Expired, with the Invite button.
    Invitable,
}

// A card that changes with a late answer, once the player joins or the request expires, and
// again when its Invite button goes away.
struct Posted {
    player: RankedName,
    uuid: Option<PlayerUuid>,
    facts: Facts,
    // A ban rules the Accept button out, also once the ban ends.
    accept: bool,
    // The end of the request, and then of the Invite button.
    until: Instant,
    // The request expired, and the card has the Invite button.
    expired: bool,
    // The card gets the Invite button once the request expires. A ban that the card shows or a
    // newer request from the player rules it out.
    invitable: bool,
    // The presses of the Invite button, by interaction ID, whose sent invite ends the button.
    invites: Vec<NonZeroU64>,
    post: EditablePost,
}

#[derive(Default)]
pub struct JoinCards {
    posted: Vec<Posted>,
}

impl Core {
    fn join_card(&self, posted: &Posted, shown: Shown) -> Card {
        let player = OutsideText::from(&posted.player.name);
        let (mark, text, color, button) = match shown {
            Shown::Open => (
                self.mark(Mark::JoinRequest),
                format!("**{player}** wants to join the guild."),
                YELLOW,
                posted.accept.then_some((ACCEPT, "Accept")),
            ),
            Shown::Joined => (
                self.mark(Mark::Joined),
                format!("**{player}** joined the guild."),
                GREEN,
                None,
            ),
            Shown::Expired | Shown::Invitable => (
                "⌛".into(),
                format!("The request from **{player}** expired."),
                RED,
                matches!(shown, Shown::Invitable).then_some((INVITE, "Invite")),
            ),
        };
        let mut sections = vec![format!("## {mark} Join request\n{text}")];
        sections.extend(posted.facts.sections(!matches!(shown, Shown::Open)));
        let buttons = button
            .map(|(prefix, label)| self::button(prefix, label, &posted.player.name))
            .into_iter()
            .collect();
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
        let first = self.link_and_ban(Some(uuid), &Ok(Some(ban.reason.clone())));
        self.edit_join_cards(|_, card| {
            let changes = card.uuid == Some(uuid) && !card.expired && card.facts.first != first;
            if changes {
                card.facts.first.clone_from(&first);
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
        let mut rest: Vec<String> = uuid
            .and_then(|uuid| self.history(uuid))
            .into_iter()
            .collect();
        if !check.note.is_empty() {
            rest.push(check.note);
        }
        let facts = Facts {
            first: self.link_and_ban(uuid, &check.ban),
            level: Lines::of(level, self.level_waits(), |level| {
                self.level_lines(&player.name, &level)
            }),
            coleweight: Lines::of(coleweight, COLEWEIGHT_WAITS.into(), |read| {
                coleweight_line(&read)
            }),
            waitlist: self.waitlist_line(uuid),
            rest,
        };
        let mut actions = uuid.map_or_else(Vec::new, |uuid| self.requested_again(uuid));
        let mut posted = Posted {
            player,
            uuid,
            facts,
            accept,
            until: now + REQUEST_TIME,
            expired: false,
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

    pub(super) fn late_join_level(&mut self, uuid: PlayerUuid, level: &FoundLevel) -> Vec<Action> {
        self.late_answer(uuid, |core, card| {
            let waits = card.facts.level.waits;
            if waits {
                card.facts.level = Lines::found(core.level_lines(&card.player.name, level));
            }
            waits
        })
    }

    pub(super) fn late_join_coleweight(
        &mut self,
        uuid: PlayerUuid,
        read: &FoundColeweight,
    ) -> Vec<Action> {
        self.late_answer(uuid, |_, card| {
            let waits = card.facts.coleweight.waits;
            if waits {
                card.facts.coleweight = Lines::found(coleweight_line(read));
            }
            waits
        })
    }

    fn late_answer(
        &mut self,
        uuid: PlayerUuid,
        add: impl Fn(&Self, &mut Posted) -> bool,
    ) -> Vec<Action> {
        self.edit_join_cards(|core, card| card.uuid == Some(uuid) && add(core, card))
    }

    fn edit_join_cards(&mut self, change: impl Fn(&Self, &mut Posted) -> bool) -> Vec<Action> {
        let mut posted = std::mem::take(&mut self.join_cards.posted);
        let mut actions = Vec::new();
        for card in &mut posted {
            if !change(self, card) {
                continue;
            }
            let shown = if card.expired {
                Shown::Invitable
            } else {
                Shown::Open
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
        self.end_join_requests(Shown::Expired, |_, card| card.expired && !card.invitable)
    }

    pub(super) fn expire_join_requests(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.end_join_requests(Shown::Expired, |core, card| {
            let banned = card.uuid.is_some_and(|uuid| core.bans.of(uuid).is_some());
            match card.expired {
                true => banned || now >= card.until,
                false => now >= card.until && (banned || !card.invitable),
            }
        });
        actions.extend(self.edit_join_cards(|_, card| {
            let expires = !card.expired && now >= card.until;
            if expires {
                card.expired = true;
                card.until += INVITE_BUTTON_TIME;
            }
            expires
        }));
        actions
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
            let last = self.join_card(&card, shown);
            actions.extend(card.post.end(last, &mut self.posts));
        }
        actions
    }
}
