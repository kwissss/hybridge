use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{GREEN, RED, YELLOW, alert};
use super::disabled::Feature;
use super::member_list::Membership;
use super::offers::{Held, Offer};
use super::posts::Owner;
use super::{
    Action, AlertKind, Button, Card, Core, MessageRef, Part, PlayerUuid, Post, Press, Response,
};

// Each player in line fills one cell, so a longer queue shows a full bar.
const BAR_CELLS: usize = 10;
const SIGN_UP: &str = "waitlist:";

// What a button of the sign-up message does: join or leave.
pub(super) fn sign_up_button(id: &str) -> Option<&str> {
    id.strip_prefix(SIGN_UP)
}

// The waitlist as the store keeps it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WaitlistState {
    // Discord members with a link, first in line first.
    pub queue: Vec<NonZeroU64>,
    // The sign-up message with the Join and Leave buttons.
    pub sign_up: Option<MessageRef>,
    pub offers: Vec<Offer>,
}

#[derive(Default)]
pub struct Waitlist {
    pub(super) queue: Vec<NonZeroU64>,
    sign_up: Option<MessageRef>,
    pub(super) offers: Vec<Held>,
    // As the store held them at start, with the time left, until the first event gives a time.
    pub(super) pending: Vec<Offer>,
    // A read of the guild info for a free slot is on its way.
    pub(super) checking: bool,
    pub(super) last_check: Option<Instant>,
    // The free slots wait for a member list that shows who is outside the guild.
    pub(super) waits_for_list: bool,
    // The sign-up message waits for Discord to tell whether the bot can post in its channel.
    pub(super) sign_up_waits: bool,
}

impl Waitlist {
    pub fn new(state: WaitlistState) -> Self {
        Self {
            queue: state.queue,
            sign_up: state.sign_up,
            pending: state.offers,
            ..Self::default()
        }
    }

    pub(super) fn queue_index(&self, member: NonZeroU64) -> Option<usize> {
        self.queue.iter().position(|&queued| queued == member)
    }

    pub(super) fn offer_index(&self, member: NonZeroU64) -> Option<usize> {
        self.offers.iter().position(|offer| offer.member == member)
    }
}

pub(super) fn waiting(count: usize) -> String {
    match count {
        0 => "Nobody is waiting.".into(),
        1 => "1 player is waiting.".into(),
        count => format!("{count} players are waiting."),
    }
}

fn sign_up_card(count: usize) -> Card {
    let filled = count.min(BAR_CELLS);
    let bar = "🟩".repeat(filled) + &"⬜".repeat(BAR_CELLS - filled);
    let sections = vec![
        "## ⏳ Waitlist\nThe guild is full. Press **Join** to wait for a free slot. You get a DM when it's yours.".into(),
        format!("{bar}\n**{}**", waiting(count)),
        "-# You need a linked Minecraft account. Run /link first.".into(),
    ];
    Card::new(GREEN, None, sections, sign_up_buttons())
}

fn sign_up_buttons() -> Vec<Button> {
    vec![
        Button {
            id: format!("{SIGN_UP}join"),
            label: "Join",
            danger: false,
            emoji: None,
            disabled: false,
        },
        Button {
            id: format!("{SIGN_UP}leave"),
            label: "Leave",
            danger: false,
            emoji: None,
            disabled: false,
        },
    ]
}

fn closed(message: MessageRef) -> Action {
    let text = "## ⏳ Waitlist\nThe waitlist is closed.".to_string();
    Action::EditMessage {
        message,
        card: Card::new(RED, None, vec![text], sign_up_buttons()),
        enabled: false,
    }
}

impl Core {
    pub(super) fn waitlist_open(&self) -> bool {
        self.can_run(Feature::Waitlist)
    }

    pub(super) fn waitlist_sign_up(&self) -> Option<NonZeroU64> {
        self.waitlist.sign_up.map(|message| message.channel)
    }

    // The place of a player in the queue, counted from 1, through their link.
    pub(super) fn queue_place(&self, uuid: PlayerUuid) -> Option<usize> {
        let member = self.link_of_uuid(uuid)?.discord;
        Some(self.waitlist.queue_index(member)? + 1)
    }

    // A sign-up message that went missing, such as after a failed post, comes back at start.
    pub(super) fn start_waitlist(&mut self, now: Instant) -> Vec<Action> {
        self.start_offers(now);
        match (self.settings.waitlist_channel(), self.waitlist.sign_up) {
            (Some(channel), Some(message)) if message.channel == channel => vec![],
            _ => self.waitlist_moved(now),
        }
    }

    // The sign-up channel changed: the old message closes, and the new channel gets one.
    pub(super) fn waitlist_moved(&mut self, now: Instant) -> Vec<Action> {
        let mut actions: Vec<Action> = self
            .waitlist
            .sign_up
            .take()
            .map(closed)
            .into_iter()
            .collect();
        if !actions.is_empty() {
            actions.push(self.save_waitlist(now));
        }
        self.waitlist.sign_up_waits = !self.access().known();
        if self.waitlist.sign_up_waits {
            return actions;
        }
        if let Some(channel) = self.access().waitlist_channel() {
            let card = sign_up_card(self.waitlist.queue.len());
            let (_, post) = self
                .posts
                .post(Owner::SignUp(channel), Post::Card { channel, card });
            actions.push(post);
        }
        actions
    }

    // The sign-up message leaves with the bridge's server. Only a bot that is still on that
    // server can close it.
    pub(super) fn forget_sign_up(&mut self, close: bool, now: Instant) -> Vec<Action> {
        let Some(message) = self.waitlist.sign_up.take() else {
            return vec![];
        };
        let mut actions: Vec<Action> = close.then(|| closed(message)).into_iter().collect();
        actions.push(self.save_waitlist(now));
        actions
    }

    pub(super) fn sign_up_deleted(&mut self, messages: &[NonZeroU64], now: Instant) -> Vec<Action> {
        let sign_up = self.waitlist.sign_up;
        if !sign_up.is_some_and(|sign_up| messages.contains(&sign_up.message)) {
            return vec![];
        }
        self.waitlist.sign_up = None;
        let mut actions = vec![self.save_waitlist(now)];
        actions.extend(self.waitlist_moved(now));
        actions
    }

    pub(super) fn sign_up_posted(
        &mut self,
        channel: NonZeroU64,
        message: Option<MessageRef>,
        now: Instant,
    ) -> Vec<Action> {
        let current = self.settings.waitlist_channel() == Some(channel);
        match message {
            Some(message) if current => {
                self.waitlist.sign_up = Some(message);
                vec![self.save_waitlist(now)]
            }
            // The channel changed while Discord posted it.
            Some(message) => vec![closed(message)],
            None if current => {
                let text = format!(
                    "Hybridge could not post the waitlist sign-up message in <#{channel}>. Check that the bot can view and post in that channel."
                );
                vec![Action::alert(AlertKind::SignUpNotPosted, alert(text, RED))]
            }
            None => vec![],
        }
    }

    pub(super) fn waitlist_pressed(
        &mut self,
        press: Press,
        action: &str,
        now: Instant,
    ) -> Vec<Action> {
        let reply = |text: &str, color| Action::Respond {
            interaction: press.interaction.clone(),
            response: Response::PrivateCard(Card::titled("Waitlist", text, color)),
        };
        let member = press.user;
        let place = self.waitlist.queue_index(member);
        let offered = self.waitlist.offer_index(member).is_some();
        match (action, place) {
            ("join", _) if !self.waitlist_open() => vec![reply("The waitlist is closed.", RED)],
            ("join", _) if offered => {
                vec![reply("You have an offer already. Check your DMs.", GREEN)]
            }
            ("join", Some(index)) => {
                let text = format!("You are number {} on the waitlist.", index + 1);
                vec![reply(&text, GREEN)]
            }
            ("join", None) => {
                let Some(link) = self.links.of_discord(member) else {
                    let text = "You need a linked Minecraft account to join the waitlist. Run /link first.";
                    return vec![reply(text, RED)];
                };
                if self.membership(link.uuid) == Membership::In {
                    return vec![reply("You are already in the guild.", RED)];
                }
                if self.bans.of(link.uuid).is_some() {
                    let text = "You are banned from the guild, so you can't join the waitlist.";
                    return vec![reply(text, RED)];
                }
                self.waitlist.queue.push(member);
                let text = format!(
                    "You're number {} on the waitlist. You get a DM when a slot is yours.",
                    self.waitlist.queue.len()
                );
                let mut actions = vec![reply(&text, GREEN)];
                actions.extend(self.queue_changed(now));
                self.check_slots(now);
                actions
            }
            ("leave", Some(index)) => {
                self.waitlist.queue.remove(index);
                let mut actions = vec![reply("You left the waitlist.", GREEN)];
                actions.extend(self.queue_changed(now));
                actions
            }
            ("leave", None) => vec![reply("You are not on the waitlist.", RED)],
            _ => vec![],
        }
    }

    // An officer took a player out of the queue on the Joining page.
    pub(super) fn remove_from_queue(
        &mut self,
        member: NonZeroU64,
        officer: NonZeroU64,
        now: Instant,
    ) -> Vec<Action> {
        let Some(index) = self.waitlist.queue_index(member) else {
            return vec![];
        };
        self.waitlist.queue.remove(index);
        let mut actions = self.queue_changed(now);
        let text = format!("<@{officer}> removed <@{member}> from the waitlist.");
        actions.push(Action::audit(Card::titled("Waitlist", &text, YELLOW)));
        actions
    }

    // A banned player would only waste a slot.
    pub(super) fn ban_left_waitlist(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let mut actions = self.end_banned_offers(uuid);
        let offer_ended = !actions.is_empty();
        let before = self.waitlist.queue.len();
        let links = &self.links;
        self.waitlist.queue.retain(|member| {
            links
                .of_discord(*member)
                .is_none_or(|link| link.uuid != uuid)
        });
        if self.waitlist.queue.len() != before {
            actions.extend(self.queue_changed(now));
        } else if offer_ended {
            actions.push(self.save_waitlist(now));
        }
        if offer_ended {
            self.check_slots(now);
        }
        actions
    }

    pub(super) fn queue_changed(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = vec![self.save_waitlist(now)];
        actions.extend(self.sign_up_edit());
        actions
    }

    pub(super) fn sign_up_edit(&self) -> Option<Action> {
        let message = self.waitlist.sign_up?;
        Some(Action::EditMessage {
            message,
            card: sign_up_card(self.waitlist.queue.len()),
            enabled: true,
        })
    }

    pub(super) fn sign_up_reached(&self) -> bool {
        self.waitlist_sign_up()
            .is_none_or(|channel| self.access().can_post_known(channel))
    }

    pub(super) fn save_waitlist(&self, now: Instant) -> Action {
        Action::Save(Part::Waitlist(WaitlistState {
            queue: self.waitlist.queue.clone(),
            sign_up: self.waitlist.sign_up,
            offers: self
                .waitlist
                .offers
                .iter()
                .map(|held| held.stored(now))
                .collect(),
        }))
    }
}
