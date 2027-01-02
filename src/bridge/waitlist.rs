use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{GREEN, RED, YELLOW};
use super::disabled::Feature;
use super::log_entry::LogEntry;
use super::member_list::Membership;
use super::posts::Owner;
use super::setting::Settings;
use super::standing_post::{StandingFeature, StandingPost};
use super::{
    Action, AlertKind, Button, ButtonKind, Card, Core, Mark, MessageRef, Part, PlayerUuid,
    PostOutcome, Press, Response,
};
use offers::{End, Held};
use sign_ups::{LEFT_FIRST, LevelChecks};

mod offers;
mod sign_ups;

pub use offers::Offer;
pub(super) use offers::offer_button;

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

// Whether a Discord member may wait in the queue or hold a slot.
enum Eligibility {
    Eligible(PlayerUuid),
    NoLink,
    InGuild,
    Banned,
    // The member list can't tell yet whether the player is in the guild.
    NotKnownYet(PlayerUuid),
}

// What an event changed, which decides the follow-up.
enum Change {
    // The bridge learned or forgot the ID of the sign-up message or of an offer's DM.
    Message,
    JoinedQueue,
    LeftQueue,
    OfferEnded(Held, End),
}

#[derive(Default)]
pub struct Waitlist {
    queue: Vec<NonZeroU64>,
    sign_up: StandingPost,
    offers: Vec<Held>,
    // As the store held them at start, with the time left, until the first event gives a time.
    pending: Vec<Offer>,
    // A read of the guild info for a free slot is on its way.
    checking: bool,
    last_check: Option<Instant>,
    // The free slots wait for a member list that shows who is outside the guild.
    waits_for_list: bool,
    pub(super) level_checks: LevelChecks,
}

impl Waitlist {
    pub fn new(state: WaitlistState) -> Self {
        Self {
            queue: state.queue,
            sign_up: StandingPost::new(state.sign_up),
            pending: state.offers,
            ..Self::default()
        }
    }

    fn queue_index(&self, member: NonZeroU64) -> Option<usize> {
        self.queue.iter().position(|&queued| queued == member)
    }

    fn offer_index(&self, member: NonZeroU64) -> Option<usize> {
        self.offers.iter().position(|offer| offer.member == member)
    }
}

pub(super) fn waiting(count: usize) -> String {
    waiting_as(count, &count.to_string())
}

fn waiting_as(count: usize, shown: &str) -> String {
    match count {
        0 => "Nobody is waiting.".into(),
        1 => format!("{shown} player is waiting."),
        _ => format!("{shown} players are waiting."),
    }
}

fn sign_up_card(count: usize) -> Card {
    let filled = count.min(BAR_CELLS);
    let bar = "🟩".repeat(filled) + &"⬜".repeat(BAR_CELLS - filled);
    let sections = vec![
        "## ⏳ Waitlist\nThe guild is full. Press **Join** to wait for a free slot. You get a DM when it's yours.".into(),
        format!("{bar}\n{}", waiting_as(count, &format!("**{count}**"))),
        "-# You need a linked Minecraft account. Run /link first.".into(),
    ];
    Card::new(GREEN, None, sections, sign_up_buttons())
}

fn sign_up_buttons() -> Vec<Button> {
    vec![
        Button {
            id: format!("{SIGN_UP}join"),
            label: "Join",
            kind: ButtonKind::Grey,
            emoji: None,
            disabled: false,
        },
        Button {
            id: format!("{SIGN_UP}leave"),
            label: "Leave",
            kind: ButtonKind::Red,
            emoji: None,
            disabled: false,
        },
    ]
}

impl StandingFeature for Waitlist {
    const ICON: Mark = Mark::PageJoining;
    const NOT_POSTED: (AlertKind, &'static str) =
        (AlertKind::SignUpNotPosted, "Sign-up message not posted");
    const WITHOUT_ID: (AlertKind, &'static str) = (
        AlertKind::SignUpWithoutId,
        "Sign-up message can't be updated",
    );

    fn standing(core: &mut Core) -> &mut StandingPost {
        &mut core.waitlist.sign_up
    }

    fn channel(settings: &Settings) -> Option<NonZeroU64> {
        settings.waitlist_channel()
    }

    fn owner(core: &Core, channel: NonZeroU64) -> Owner {
        Owner::SignUp(channel, core.waitlist.queue.len())
    }

    fn card(core: &mut Core) -> Card {
        sign_up_card(core.waitlist.queue.len())
    }

    fn closed_card() -> Card {
        let text = "## ⏳ Waitlist\nThe waitlist is closed.".to_string();
        Card::new(RED, None, vec![text], sign_up_buttons())
    }

    fn save(core: &mut Core, now: Instant) -> Vec<Action> {
        core.follow_up(vec![Change::Message], now)
    }
}

impl Core {
    pub(super) fn waitlist_open(&self) -> bool {
        self.can_run(Feature::Waitlist)
    }

    pub(super) fn waitlist_sign_up(&self) -> Option<NonZeroU64> {
        self.waitlist.sign_up.channel()
    }

    // The Discord members in the queue, first in line first.
    pub(super) fn queued_members(&self) -> &[NonZeroU64] {
        &self.waitlist.queue
    }

    // The place of a player in the queue, counted from 1, through their link.
    pub(super) fn queue_place(&self, uuid: PlayerUuid) -> Option<usize> {
        let member = self.link_of_uuid(uuid)?.discord;
        Some(self.waitlist.queue_index(member)? + 1)
    }

    pub(super) fn start_waitlist(&mut self, now: Instant) -> Vec<Action> {
        self.start_offers(now);
        self.start_standing::<Waitlist>(now)
    }

    pub(super) fn sign_up_posted(
        &mut self,
        channel: NonZeroU64,
        shown: usize,
        outcome: PostOutcome,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = self.standing_posted::<Waitlist>(channel, outcome, now);
        // After a join and a leave, the posted card still shows the right number.
        let changed = shown != self.waitlist.queue.len();
        actions.extend(self.edit_standing::<Waitlist>(changed));
        actions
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
        match action {
            "join" => self.join_pressed(press, now),
            "leave" => {
                let withdrawn = self.withdraw_sign_ups(member);
                let index = self.waitlist.queue_index(member);
                let answer = match index {
                    Some(_) => reply("You left the waitlist.", GREEN),
                    None if withdrawn.is_empty() => reply("You are not on the waitlist.", RED),
                    None => reply(LEFT_FIRST, GREEN),
                };
                let mut actions = vec![answer];
                actions.extend(withdrawn);
                if let Some(index) = index {
                    self.waitlist.queue.remove(index);
                    actions.extend(self.follow_up(vec![Change::LeftQueue], now));
                }
                actions
            }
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
        let mut actions = self.follow_up(vec![Change::LeftQueue], now);
        let entry = LogEntry::new(Mark::PageJoining, "Removed from the waitlist", YELLOW)
            .about(self.links.of_discord(member).map(|link| link.uuid))
            .fact("Member", format!("<@{member}>"))
            .fact("By", format!("<@{officer}>"));
        actions.push(Action::audit(entry));
        actions
    }

    // A banned player would only waste a slot.
    pub(super) fn ban_left_waitlist(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let mut changes = self.end_offers_of(uuid, End::Banned);
        let before = self.waitlist.queue.len();
        let links = &self.links;
        self.waitlist.queue.retain(|member| {
            links
                .of_discord(*member)
                .is_none_or(|link| link.uuid != uuid)
        });
        if self.waitlist.queue.len() != before {
            changes.push(Change::LeftQueue);
        }
        self.follow_up(changes, now)
    }

    fn eligibility(&self, member: NonZeroU64) -> Eligibility {
        let Some(uuid) = self.links.of_discord(member).map(|link| link.uuid) else {
            return Eligibility::NoLink;
        };
        match self.membership(uuid) {
            Membership::In => Eligibility::InGuild,
            Membership::Outside | Membership::Unknown | Membership::MaybeRenamed
                if self.bans.of(uuid).is_some() || self.bans.hold_for(member) =>
            {
                Eligibility::Banned
            }
            Membership::Unknown => Eligibility::NotKnownYet(uuid),
            Membership::Outside | Membership::MaybeRenamed => Eligibility::Eligible(uuid),
        }
    }

    // Each change of the waitlist ends here, so no caller picks the save, the edits, or the
    // check of the free slots by itself.
    fn follow_up(&mut self, changes: Vec<Change>, now: Instant) -> Vec<Action> {
        if changes.is_empty() {
            return vec![];
        }
        let mut actions = Vec::new();
        let mut queue_changed = false;
        let mut check = false;
        let mut slot_taken = false;
        for change in changes {
            match change {
                Change::Message => {}
                Change::JoinedQueue => {
                    queue_changed = true;
                    check = true;
                }
                Change::LeftQueue => queue_changed = true,
                Change::OfferEnded(offer, end) => {
                    // A player who joined takes one slot, so their other offers free theirs.
                    check |= end.frees_slot() || slot_taken;
                    slot_taken |= !end.frees_slot();
                    actions.extend(self.offer_ended(offer, end));
                }
            }
        }
        actions.push(self.save_waitlist(now));
        if queue_changed {
            actions.extend(self.sign_up_edit());
        }
        if check {
            self.check_slots(now);
        }
        actions
    }

    pub(super) fn waitlist_access(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.standing_access::<Waitlist>(now);
        actions.extend(self.edit_standing::<Waitlist>(false));
        actions
    }

    fn sign_up_edit(&mut self) -> Option<Action> {
        let card = sign_up_card(self.waitlist.queue.len());
        self.waitlist.sign_up.edit(card)
    }

    fn save_waitlist(&self, now: Instant) -> Action {
        Action::Save(Part::Waitlist(WaitlistState {
            queue: self.waitlist.queue.clone(),
            sign_up: self.waitlist.sign_up.message(),
            offers: self
                .waitlist
                .offers
                .iter()
                .map(|held| held.stored(now))
                .collect(),
        }))
    }
}
