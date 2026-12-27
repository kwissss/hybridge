use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::answer_style::{decimals, thousands};
use super::cards::{GREEN, RED, YELLOW};
use super::commands;
use super::commands::skyblock::levels_line;
use super::commands::{ModerationCommand, guild};
use super::directory::{Player, Unknown};
use super::discord_text::OutsideText;
use super::join_checks::{FoundColeweight, FoundLevel, Wanted};
use super::joining::JoinFinding;
use super::lookup_answers::needed;
use super::lookups::Profile;
use super::member_list::Membership;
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

const COLEWEIGHT_WAITS: &str = "⛏️ Still looking up the coleweight.";

fn coleweight_line(read: &FoundColeweight) -> String {
    match read {
        Ok(Some(read)) => format!(
            "⛏️ {} coleweight ({}), place {}.",
            decimals(read.weight),
            OutsideText::from(&read.profile),
            thousands(u64::from(read.place))
        ),
        Ok(None) => "⛏️ No coleweight, because the SkyBlock API is hidden.".into(),
        Err(text) => format!(
            "⛏️ Couldn't check the coleweight. {}",
            OutsideText::from(text)
        ),
    }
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

// What the bridge found out about a join request before its SkyBlock level and coleweight.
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
#[derive(Clone)]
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
enum Shown {
    Open,
    Joined,
    Expired,
    // Expired, with the Invite button.
    Invitable,
}

// The lines about one part of the card.
struct Lines {
    text: Option<String>,
    // The answer is still on its way.
    waits: bool,
}

impl Lines {
    fn found(text: String) -> Self {
        Self {
            text: Some(text),
            waits: false,
        }
    }

    fn of<T>(part: Wanted<T>, waiting: String, text: impl FnOnce(T) -> String) -> Self {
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

struct Facts {
    // The link and the ban.
    first: String,
    level: Lines,
    coleweight: Lines,
    waitlist: Option<String>,
    // The sections after the facts.
    rest: Vec<String>,
}

impl Facts {
    // A card that ended does not say that an answer is on its way.
    fn sections(&self, ended: bool) -> Vec<String> {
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

// A card that changes with a late answer, once the player joins or the request expires, and
// again when its Invite button goes away.
struct Posted {
    player: String,
    uuid: Option<PlayerUuid>,
    facts: Facts,
    // A ban at the time of the request rules the Accept button out.
    accept: bool,
    // The card changed before Discord named its message.
    changed: bool,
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
}

impl Core {
    fn join_card(&self, posted: &Posted, shown: Shown) -> Card {
        let player = OutsideText::from(&posted.player);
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
            .map(|(prefix, label)| self::button(prefix, label, &posted.player))
            .into_iter()
            .collect();
        Card::in_depth(color, posted.uuid, sections, buttons)
    }

    // None while Discord has not named the message.
    fn edit_join_card(&self, posted: &Posted, shown: Shown) -> Option<Action> {
        Some(Action::EditMessage {
            message: posted.message?,
            card: self.join_card(posted, shown),
            enabled: matches!(shown, Shown::Open | Shown::Invitable),
            pings: Vec::new(),
        })
    }

    // Officers see join requests where they talk, or else where alerts go.
    fn join_card_channel(&self, player: &str) -> Option<NonZeroU64> {
        let channel = self.access().officer_or_log_channel();
        channel.filter(|_| commands::valid_player_name(player))
    }

    // The card waits for the SkyBlock level and the coleweight until this time at the latest.
    pub(super) fn join_request(
        &mut self,
        player: &str,
        check: JoinCheck,
        until: Instant,
        now: Instant,
    ) -> Vec<Action> {
        match check.uuid {
            Some(uuid) if self.join_card_channel(player).is_some() => {
                self.join_card_checks(player, uuid, check, until, now)
            }
            _ => vec![],
        }
    }

    // Only the UUID is new on the card. The rest stays as it was at the request.
    pub(super) fn join_card_found(
        &mut self,
        tag: PostTag,
        requested: Instant,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        if !self.join_cards.posted.iter().any(|card| card.tag == tag) {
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
            if card.tag == tag {
                card.uuid = Some(uuid);
            }
        }
        // announce gives the name to the guild notification of a join before it gives it to the card,
        // so a join that waited for the same name is on record here.
        if self.joined_since(uuid, requested) || self.membership(uuid) == Membership::In {
            actions.extend(self.end_join_requests(Shown::Joined, |_, card| card.tag == tag));
        }
        actions
    }

    pub(super) fn post_join_card(
        &mut self,
        player: &str,
        check: JoinCheck,
        level: Wanted<FoundLevel>,
        coleweight: Wanted<FoundColeweight>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(channel) = self.join_card_channel(player) else {
            return vec![];
        };
        let uuid = check.uuid;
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
                self.level_lines(player, &level)
            }),
            coleweight: Lines::of(coleweight, COLEWEIGHT_WAITS.into(), |read| {
                coleweight_line(&read)
            }),
            waitlist: self.waitlist_line(uuid),
            rest,
        };
        let mut actions = uuid.map_or_else(Vec::new, |uuid| self.requested_again(uuid));
        let mut posted = Posted {
            player: player.into(),
            uuid,
            facts,
            accept,
            changed: false,
            until: now + REQUEST_TIME,
            expired: false,
            invitable: accept,
            invites: Vec::new(),
            tag: PostTag::default(),
            message: None,
        };
        let card = self.join_card(&posted, Shown::Open);
        let (tag, post) = self
            .posts
            .post(Owner::JoinCard, Post::Card { channel, card });
        posted.tag = tag;
        self.join_cards.posted.push(posted);
        actions.push(post);
        actions
    }

    fn level_waits(&self) -> String {
        format!(
            "{} Still looking up the SkyBlock level.",
            self.mark(Mark::SkyBlockLevel)
        )
    }

    fn level_lines(&self, player: &str, level: &FoundLevel) -> String {
        let mark = self.mark(Mark::SkyBlockLevel);
        match needed(level, player) {
            Ok(Progress { level, levels }) => format!("{mark} SkyBlock level {level}.\n{levels}"),
            Err(text) => format!(
                "{mark} Couldn't check the SkyBlock level. {}",
                OutsideText::from(&text)
            ),
        }
    }

    pub(super) fn late_join_level(&mut self, uuid: PlayerUuid, level: &FoundLevel) -> Vec<Action> {
        self.late_answer(uuid, |core, card| {
            if card.facts.level.waits {
                card.facts.level = Lines::found(core.level_lines(&card.player, level));
                card.changed = true;
            }
        })
    }

    pub(super) fn late_join_coleweight(
        &mut self,
        uuid: PlayerUuid,
        read: &FoundColeweight,
    ) -> Vec<Action> {
        self.late_answer(uuid, |_, card| {
            if card.facts.coleweight.waits {
                card.facts.coleweight = Lines::found(coleweight_line(read));
                card.changed = true;
            }
        })
    }

    fn late_answer(&mut self, uuid: PlayerUuid, add: impl Fn(&Self, &mut Posted)) -> Vec<Action> {
        self.edit_changed_join_cards(|core, card| {
            if card.uuid == Some(uuid) {
                add(core, card);
            }
        })
    }

    // Edits each card that changed, now or before Discord named its message.
    fn edit_changed_join_cards(&mut self, change: impl Fn(&Self, &mut Posted)) -> Vec<Action> {
        let mut posted = std::mem::take(&mut self.join_cards.posted);
        let mut actions = Vec::new();
        for card in &mut posted {
            change(self, card);
            let shown = if card.expired {
                Shown::Invitable
            } else {
                Shown::Open
            };
            if card.changed
                && let Some(edit) = self.edit_join_card(card, shown)
            {
                card.changed = false;
                actions.push(edit);
            }
        }
        self.join_cards.posted = posted;
        actions
    }

    fn link_and_ban(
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

    fn waitlist_line(&self, uuid: Option<PlayerUuid>) -> Option<String> {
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

    pub(super) fn join_card_posted(
        &mut self,
        tag: PostTag,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let posted = &mut self.join_cards.posted;
        if message.is_none() {
            posted.retain(|card| card.tag != tag);
        } else if let Some(card) = posted.iter_mut().find(|card| card.tag == tag) {
            card.message = message;
        }
        self.edit_changed_join_cards(|_, _| {})
    }

    pub(super) fn join_cards_deleted(&mut self, messages: &[NonZeroU64]) {
        self.join_cards.posted.retain(|card| {
            card.message
                .is_none_or(|message| !messages.contains(&message.message))
        });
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
        actions.extend(self.edit_changed_join_cards(|_, card| {
            if !card.expired && now >= card.until {
                card.expired = true;
                card.changed = true;
                card.until += INVITE_BUTTON_TIME;
            }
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
            match self.edit_join_card(&card, shown) {
                Some(edit) => actions.push(edit),
                None => self.posts.ended(card.tag, self.join_card(&card, shown)),
            }
        }
        actions
    }
}
