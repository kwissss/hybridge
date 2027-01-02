use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::{Change, Eligibility};
use crate::bridge::cards::{GREEN, RED, YELLOW, unix};
use crate::bridge::chat_line::Notification;
use crate::bridge::commands::Definition;
use crate::bridge::commands::invite::INVITE;
use crate::bridge::disabled::Feature;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::editable_post::EditablePost;
use crate::bridge::guild_commands::{EntryCommand, Outcome};
use crate::bridge::guild_info::GuildInfoRead;
use crate::bridge::head_places::{head_place, in_code};
use crate::bridge::log_entry::LogEntry;
use crate::bridge::member_list::ListWanted;
use crate::bridge::posts::Owner;
use crate::bridge::send_queue::LineId;
use crate::bridge::{
    Action, AlertKind, Button, ButtonKind, Card, Core, Mark, MessageRef, PlayerUuid, Post,
    PostOutcome, PostTag, Press, Response, line_parser,
};

// An offer holds the slot this long, because the player can be offline at the invite.
const OFFER_TIME: Duration = Duration::from_secs(24 * 3600);
// While someone waits, a slot can open without a guild notification, such as after a
// leave while the bridge was offline.
const CHECK_INTERVAL: Duration = Duration::from_secs(3600);

// A free slot held for the first player in the queue, as the store keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub member: NonZeroU64,
    // The linked player.
    pub uuid: PlayerUuid,
    pub left: Duration,
    // The DM about the offer, once Discord took it.
    pub dm: Option<MessageRef>,
}

pub(super) struct Held {
    pub(super) member: NonZeroU64,
    uuid: PlayerUuid,
    until: Instant,
    // None without a DM, such as after Discord refused it.
    dm: Option<EditablePost>,
    // The lines of its invites, which can still wait in the send queue.
    invites: Vec<LineId>,
}

impl Held {
    pub(super) fn stored(&self, now: Instant) -> Offer {
        Offer {
            member: self.member,
            uuid: self.uuid,
            left: self.until.saturating_duration_since(now),
            dm: self.dm.as_ref().and_then(EditablePost::message),
        }
    }
}

// How an offer ended.
#[derive(Clone, Copy)]
pub(super) enum End {
    Later,
    Declined,
    Joined,
    Banned,
    Expired,
}

impl End {
    fn reason(self) -> &'static str {
        match self {
            Self::Later => "They pressed Later.",
            Self::Declined => "They pressed No thanks.",
            Self::Joined => "They joined the guild.",
            Self::Banned => "They got banned.",
            Self::Expired => "24 hours passed.",
        }
    }

    // What the DM says then. The answer to a press on the DM changes it already.
    fn dm_text(self, guild: &OutsideText) -> Option<(String, &'static str, u32)> {
        match self {
            Self::Later | Self::Declined => None,
            Self::Joined => Some((
                format!("You joined {guild}"),
                "You took the slot, so this offer is closed.",
                GREEN,
            )),
            Self::Banned => Some((
                format!("Your offer in {guild} ended"),
                "You are banned from the guild, so you can't take the slot.",
                RED,
            )),
            Self::Expired => Some((
                format!("Your slot in {guild} expired"),
                "You didn't join within 24 hours. If you still want to join, press Join on the sign-up message.",
                RED,
            )),
        }
    }

    // A player who joined takes the slot.
    pub(super) fn frees_slot(self) -> bool {
        !matches!(self, Self::Joined)
    }
}

const OFFER: &str = "offer:";

// What a button of the offer DM does: invite, later, or decline.
pub(in crate::bridge) fn offer_button(id: &str) -> Option<&str> {
    id.strip_prefix(OFFER)
}

fn offer_buttons() -> Vec<Button> {
    vec![
        Button {
            id: format!("{OFFER}invite"),
            label: "Send the invite again",
            kind: ButtonKind::Grey,
            emoji: None,
            disabled: false,
        },
        Button {
            id: format!("{OFFER}later"),
            label: "Later",
            kind: ButtonKind::Grey,
            emoji: None,
            disabled: false,
        },
        Button {
            id: format!("{OFFER}decline"),
            label: "No thanks",
            kind: ButtonKind::Red,
            emoji: None,
            disabled: false,
        },
    ]
}

impl Core {
    pub(super) fn start_offers(&mut self, now: Instant) {
        for offer in std::mem::take(&mut self.waitlist.pending) {
            self.waitlist.offers.push(Held {
                member: offer.member,
                uuid: offer.uuid,
                until: now + offer.left,
                dm: offer.dm.map(EditablePost::from_store),
                invites: Vec::new(),
            });
        }
    }

    // The UUID decides, so a new name keeps the offer.
    pub(in crate::bridge) fn holds_offer(&self, uuid: PlayerUuid) -> bool {
        self.waitlist.offers.iter().any(|offer| offer.uuid == uuid)
    }

    // Each open offer holds a slot, also when nobody else waits.
    pub(in crate::bridge) fn offers_hold_slots(&self) -> bool {
        !self.waitlist.offers.is_empty()
    }

    // The offer DM once the player pressed a button or the offer ended.
    fn offer_card(&self, heading: &str, text: &str, color: u32) -> Card {
        let section = format!("### 🎟️ {heading}\n{text}");
        self.direct_message(color, vec![section], Vec::new())
    }

    fn offer_end(&self, offer: &Held) -> String {
        format!("<t:{}:f>", unix(self.wall_time(offer.until)))
    }

    pub(in crate::bridge) fn check_slots(&mut self, now: Instant) {
        if !self.waitlist.queue.is_empty() {
            self.read_slots(now);
        }
    }

    // The guild info shows the free slots. One read at a time.
    pub(in crate::bridge) fn read_slots(&mut self, now: Instant) {
        if self.guild_unconfirmed() {
            self.waitlist.waits_for_list = true;
            return;
        }
        if !self.waitlist_open() || !self.can_run(Feature::WaitlistOffers) || self.waitlist.checking
        {
            return;
        }
        self.waitlist.checking = true;
        self.waitlist.last_check = Some(now);
        self.read_in_game(GuildInfoRead::FreeSlots);
    }

    // The free slots wait while the member list can't tell whether the first player in the
    // queue is in the guild, or which guild the slots are of.
    pub(in crate::bridge) fn slots_after_list(&mut self, now: Instant) {
        let first = (self.waitlist.queue.first())
            .and_then(|member| self.links.of_discord(*member))
            .map(|link| link.uuid);
        if self.waitlist.waits_for_list
            && !self.guild_unconfirmed()
            && first.is_none_or(|uuid| !self.membership(uuid).wait_for_list())
        {
            self.waitlist.waits_for_list = false;
            self.check_slots(now);
        }
    }

    // A leave or a kick frees a slot.
    pub(in crate::bridge) fn slot_freed(&mut self, kind: Notification, now: Instant) {
        if matches!(kind, Notification::LeftGuild | Notification::Kicked) {
            self.check_slots(now);
        }
    }

    pub(in crate::bridge) fn waitlist_tick(&mut self, now: Instant) -> Vec<Action> {
        let actions = self.expire_offers(now);
        if self
            .waitlist
            .last_check
            .is_none_or(|last| now >= last + CHECK_INTERVAL)
        {
            self.check_slots(now);
        }
        actions
    }

    // Each offer holds a slot, so only the slots beyond them go to the queue.
    pub(in crate::bridge) fn slots_read(&mut self, lines: &[&str], now: Instant) -> Vec<Action> {
        self.waitlist.checking = false;
        if self.guild_unconfirmed() {
            self.waitlist.waits_for_list = true;
            return vec![];
        }
        // The offer goes in a DM, and the hourly check reads the slots again.
        let Some(free) = line_parser::free_slots(lines).filter(|_| !self.server_left()) else {
            return vec![];
        };
        let mut open = free.saturating_sub(self.waitlist.offers.len());
        let mut actions = Vec::new();
        let before = self.waitlist.queue.len();
        while open > 0 && !self.waitlist.queue.is_empty() {
            let member = self.waitlist.queue.remove(0);
            match self.eligibility(member) {
                Eligibility::Eligible(uuid) => {
                    actions.extend(self.offer(member, uuid, now));
                    open -= 1;
                }
                // A player who lost the link, joined, or got banned meanwhile leaves the queue.
                Eligibility::NoLink | Eligibility::InGuild | Eligibility::Banned => {}
                Eligibility::NotKnownYet(_) => {
                    self.waitlist.queue.insert(0, member);
                    self.waitlist.waits_for_list = true;
                    self.want_member_list(ListWanted::Known, now);
                    break;
                }
            }
        }
        if self.waitlist.queue.len() != before {
            actions.extend(self.follow_up(vec![Change::LeftQueue], now));
        }
        actions
    }

    fn offer(&mut self, member: NonZeroU64, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let player = self.shown_name(&uuid);
        let mut held = Held {
            member,
            uuid,
            until: now + OFFER_TIME,
            dm: None,
            invites: Vec::new(),
        };
        let ends = self.offer_end(&held);
        let countdown = format!("<t:{}:R>", unix(self.wall_time(held.until)));
        let guild = self.guild_in_dm();
        let sections = vec![
            format!(
                "### 🎟️ A slot in {guild} is yours\nIt is free for you until {ends}, {countdown}."
            ),
            format!(
                "Hybridge invited {}**{player}**. Accept it in the game within 5 minutes of logging in, or run `/guild join {}`.",
                head_place(Some(uuid)),
                in_code(guild.plain())
            ),
            "-# Press Later to go back to the end of the waitlist, or No thanks to leave it."
                .into(),
        ];
        let entry = LogEntry::new(Mark::PageJoining, "Slot offered", GREEN)
            .about(Some(uuid))
            .fact("Player", &player)
            .fact("Member", format!("<@{member}>"))
            .fact("Until", ends);
        let card = self.direct_message(GREEN, sections, offer_buttons());
        let (tag, dm) = self.posts.post(Owner::Offer, Post::Dm { member, card });
        held.dm = Some(EditablePost::new(tag));
        self.waitlist.offers.push(held);
        // After the offer, because a failed invite names its slot.
        let mut actions = self.invite_on_own(player.plain(), uuid, member);
        actions.extend([dm, Action::audit(entry)]);
        actions
    }

    fn invite_on_own(&mut self, player: &str, uuid: PlayerUuid, member: NonZeroU64) -> Vec<Action> {
        let line = match self.guild_line(&INVITE, player, Some(uuid), "") {
            Ok(line) => line,
            Err(error) => {
                let failed = Outcome::Failed(error.text().into());
                return self.invite_answered(member, player, failed);
            }
        };
        let invite = OfferInvite {
            player: player.into(),
            uuid,
            member,
        };
        let queued = self.run_in_game(line, invite);
        if let Some(index) = self.waitlist.offer_index(member) {
            self.waitlist.offers[index].invites.push(queued);
        }
        vec![]
    }

    // The offer holds the slot either way, so the officers can reach the player another way.
    fn invite_answered(&self, member: NonZeroU64, player: &str, outcome: Outcome) -> Vec<Action> {
        let why: OutsideText = match outcome {
            Outcome::Answered(_) => return vec![],
            Outcome::Failed(reply) => reply.into(),
            outcome => outcome.reply().0,
        };
        let Some(index) = self.waitlist.offer_index(member) else {
            return vec![];
        };
        let offer = &self.waitlist.offers[index];
        let entry = LogEntry::new(Mark::Error, "Invite for an offer failed", RED)
            .uuid(Some(offer.uuid))
            .fact("Player", OutsideText::from(player))
            .fact("Until", self.offer_end(offer))
            .fact("Reason", why);
        vec![Action::alert(AlertKind::OfferInviteFailed, entry)]
    }

    pub(in crate::bridge) fn offer_dm_sent(
        &mut self,
        tag: PostTag,
        outcome: PostOutcome,
        now: Instant,
    ) -> Vec<Action> {
        let is_post = |dm: &EditablePost| dm.has_tag(tag);
        let mut offers = self.waitlist.offers.iter();
        let Some(index) = offers.position(|offer| offer.dm.as_ref().is_some_and(is_post)) else {
            return vec![];
        };
        let dm = &mut self.waitlist.offers[index].dm;
        if let PostOutcome::Message(message) = outcome {
            let edit = dm.as_mut().and_then(|dm| dm.named(message));
            let mut actions = self.follow_up(vec![Change::Message], now);
            actions.extend(edit);
            return actions;
        }
        *dm = None;
        if outcome == PostOutcome::WithoutId {
            return vec![];
        }
        let offer = &self.waitlist.offers[index];
        let entry = LogEntry::new(Mark::Error, "Offer not delivered", RED)
            .uuid(Some(offer.uuid))
            .fact("Player", self.shown_name(&offer.uuid))
            .fact("Member", format!("<@{}>", offer.member))
            .fact("Until", self.offer_end(offer))
            .fact("What to do", "Tell the member that they have a slot.");
        vec![Action::alert(AlertKind::OfferDmFailed, entry)]
    }

    pub(in crate::bridge) fn offer_dms_deleted(
        &mut self,
        messages: &[NonZeroU64],
        now: Instant,
    ) -> Vec<Action> {
        let offers = self.waitlist.offers.iter_mut();
        let deleted = offers.filter_map(|offer| offer.dm.take_if(|dm| dm.is_one_of(messages)));
        if deleted.count() == 0 {
            return vec![];
        }
        self.follow_up(vec![Change::Message], now)
    }

    pub(in crate::bridge) fn offer_pressed(
        &mut self,
        press: Press,
        action: &str,
        now: Instant,
    ) -> Vec<Action> {
        let member = press.user;
        let respond = |response| Action::Respond {
            interaction: press.interaction.clone(),
            response,
        };
        let reply = |text: &str, color| {
            respond(Response::PrivateCard(Card::titled("Waitlist", text, color)))
        };
        let Some(index) = self.waitlist.offer_index(member) else {
            return vec![reply("You have no offer now.", RED)];
        };
        let uuid = self.waitlist.offers[index].uuid;
        let player = self.shown_name(&uuid);
        match action {
            "invite" => {
                if let Some(text) = self.guild_refusal() {
                    return vec![reply(text, RED)];
                }
                let failed = self.invite_on_own(player.plain(), uuid, member);
                let text = format!(
                    "Hybridge invited {player} again. Accept it in the game within 5 minutes of logging in."
                );
                [reply(&text, GREEN)].into_iter().chain(failed).collect()
            }
            "later" => {
                let ended = self.end_offer(index, End::Later);
                self.waitlist.queue.push(member);
                let heading = format!("You are back on the waitlist of {}", self.guild_in_dm());
                let text = format!(
                    "You are number {} now. You get a DM when a slot is yours.",
                    self.waitlist.queue.len()
                );
                let card = self.offer_card(&heading, &text, YELLOW);
                let mut actions = vec![respond(Response::UpdateCard(card))];
                actions.extend(self.follow_up(vec![ended, Change::JoinedQueue], now));
                actions
            }
            "decline" => {
                let ended = self.end_offer(index, End::Declined);
                let heading = format!("You left the waitlist of {}", self.guild_in_dm());
                let text = "If you change your mind, press Join on the sign-up message.";
                let card = self.offer_card(&heading, text, YELLOW);
                let mut actions = vec![respond(Response::UpdateCard(card))];
                actions.extend(self.follow_up(vec![ended], now));
                actions
            }
            _ => vec![],
        }
    }

    // The offer holder joined the guild, through the invite or a join request.
    pub(in crate::bridge) fn offer_joined(
        &mut self,
        uuid: PlayerUuid,
        now: Instant,
    ) -> Vec<Action> {
        let ended = self.end_offers_of(uuid, End::Joined);
        self.follow_up(ended, now)
    }

    fn expire_offers(&mut self, now: Instant) -> Vec<Action> {
        let ended = self.end_offers(End::Expired, |offer| now >= offer.until);
        self.follow_up(ended, now)
    }

    // A player has two offers when their link moved to another member after the first one.
    pub(super) fn end_offers_of(&mut self, uuid: PlayerUuid, end: End) -> Vec<Change> {
        self.end_offers(end, |offer| offer.uuid == uuid)
    }

    fn end_offers(&mut self, end: End, ends: impl Fn(&Held) -> bool) -> Vec<Change> {
        self.waitlist
            .offers
            .extract_if(.., |offer| ends(offer))
            .map(|offer| Change::OfferEnded(offer, end))
            .collect()
    }

    fn end_offer(&mut self, index: usize, end: End) -> Change {
        Change::OfferEnded(self.waitlist.offers.remove(index), end)
    }

    pub(super) fn offer_ended(&mut self, offer: Held, end: End) -> Vec<Action> {
        let mut actions = Vec::new();
        let text = end.dm_text(&self.guild_in_dm());
        if let (Some(dm), Some((heading, text, color))) = (offer.dm, text) {
            let card = self.offer_card(&heading, text, color);
            actions.extend(dm.end(card, &mut self.posts));
        }
        // After the offer, nothing knows these lines, so a later ban could not stop them.
        for invite in &offer.invites {
            self.withdraw(*invite);
        }
        let entry = LogEntry::new(Mark::PageJoining, "Offer ended", YELLOW)
            .about(Some(offer.uuid))
            .fact("Player", self.shown_name(&offer.uuid))
            .fact("Member", format!("<@{}>", offer.member))
            .fact("Reason", end.reason());
        actions.push(Action::audit(entry));
        actions
    }

    pub(in crate::bridge) fn offer_lines(&self) -> Vec<String> {
        self.waitlist
            .offers
            .iter()
            .map(|offer| {
                format!(
                    "<@{}> · {} · offer ends <t:{}:R>",
                    offer.member,
                    self.shown_name(&offer.uuid),
                    unix(self.wall_time(offer.until))
                )
            })
            .collect()
    }
}

// The invite of a waitlist offer.
struct OfferInvite {
    player: String,
    uuid: PlayerUuid,
    member: NonZeroU64,
}

impl EntryCommand for OfferInvite {
    fn definition(&self) -> &'static Definition {
        &INVITE
    }

    fn player(&self) -> &str {
        &self.player
    }

    fn uuid(&self) -> Option<PlayerUuid> {
        Some(self.uuid)
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, _: Instant) -> Vec<Action> {
        core.invite_answered(self.member, &self.player, outcome)
    }
}
