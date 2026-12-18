use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::{self, Notification};
use super::commands::result_embed;
use super::directory::UuidUse;
use super::embeds::{GREEN, RED, YELLOW, alert, escaped, unix};
use super::panel_pages::Area;
use super::{Action, Button, ButtonPress, Card, Core, MessageRef, Response};

// An offer holds the slot this long, because the player can be offline at the invite.
const OFFER_TIME: Duration = Duration::from_secs(24 * 3600);
// While someone waits, a slot can open without a guild notification, such as after a
// leave while the bridge was offline.
const CHECK_INTERVAL: Duration = Duration::from_secs(3600);

// A free slot held for the first player in the queue, as the store keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    pub member: NonZeroU64,
    // The linked player when the offer started.
    pub player: String,
    // Lowercase, without dashes, once Mojang named it.
    pub uuid: Option<String>,
    pub left: Duration,
    // The DM about the offer, once Discord took it.
    pub dm: Option<MessageRef>,
}

pub(super) struct Held {
    pub(super) member: NonZeroU64,
    pub(super) player: String,
    uuid: Option<String>,
    pub(super) until: Instant,
    dm: Option<MessageRef>,
}

impl Held {
    pub(super) fn stored(&self, now: Instant) -> Offer {
        Offer {
            member: self.member,
            player: self.player.clone(),
            uuid: self.uuid.clone(),
            left: self.until.saturating_duration_since(now),
            dm: self.dm,
        }
    }
}

fn offer_buttons() -> Vec<Button> {
    vec![
        Button {
            id: "offer:invite".into(),
            label: "Send the invite again",
            danger: false,
        },
        Button {
            id: "offer:later".into(),
            label: "Later",
            danger: false,
        },
        Button {
            id: "offer:decline".into(),
            label: "No thanks",
            danger: true,
        },
    ]
}

// The offer DM once the player pressed a button or the offer ended.
fn offer_card(player: &str, text: &str, color: u32, buttons: Vec<Button>) -> Card {
    let section = format!("## 🎟️ Waitlist offer\n{text}");
    Card::new(color, Some(player), vec![section], buttons)
}

impl Core {
    pub(super) fn start_offers(&mut self, now: Instant) {
        for offer in std::mem::take(&mut self.waitlist.pending) {
            self.waitlist.offers.push(Held {
                member: offer.member,
                player: offer.player,
                uuid: offer.uuid,
                until: now + offer.left,
                dm: offer.dm,
            });
        }
    }

    // The UUID decides where both are known, so a new name keeps the offer. The name decides
    // only while Mojang has not named the UUID.
    pub(super) fn offer_of(&self, player: &str, uuid: Option<&str>) -> Option<usize> {
        self.waitlist
            .offers
            .iter()
            .position(|offer| match (offer.uuid.as_deref(), uuid) {
                (Some(held), Some(uuid)) => held == uuid,
                _ => offer.player.eq_ignore_ascii_case(player),
            })
    }

    pub(super) fn offer_uuid_found(
        &mut self,
        member: NonZeroU64,
        uuid: String,
        now: Instant,
    ) -> Vec<Action> {
        let Some(index) = self.waitlist.offer_index(member) else {
            return vec![];
        };
        self.waitlist.offers[index].uuid = Some(uuid);
        vec![self.save_waitlist(now)]
    }

    fn offer_end(&self, offer: &Held) -> String {
        format!("<t:{}:f>", unix(self.wall_time(offer.until)))
    }

    pub(super) fn check_slots(&mut self, now: Instant) {
        if !self.waitlist.queue.is_empty() {
            self.read_slots(now);
        }
    }

    // The guild info shows the free slots. One read at a time.
    pub(super) fn read_slots(&mut self, now: Instant) {
        if !self.waitlist_open() || self.waitlist.checking {
            return;
        }
        self.waitlist.checking = true;
        self.waitlist.last_check = Some(now);
        self.query_slots();
    }

    // A leave or a kick frees a slot.
    pub(super) fn slot_freed(&mut self, kind: Notification, now: Instant) {
        if matches!(kind, Notification::LeftGuild | Notification::Kicked) {
            self.check_slots(now);
        }
    }

    pub(super) fn waitlist_tick(&mut self, now: Instant) -> Vec<Action> {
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
    pub(super) fn slots_read(&mut self, lines: &[&str], now: Instant) -> Vec<Action> {
        self.waitlist.checking = false;
        let Some(free) = chat_line::free_slots(lines) else {
            return vec![];
        };
        let mut open = free.saturating_sub(self.waitlist.offers.len());
        let mut actions = Vec::new();
        let before = self.waitlist.queue.len();
        while open > 0 && !self.waitlist.queue.is_empty() {
            let member = self.waitlist.queue.remove(0);
            // A player who lost the link or joined meanwhile leaves the queue.
            let Some(player) = self
                .links
                .of_discord(member)
                .map(|link| self.link_name(link).to_string())
            else {
                continue;
            };
            if self.roster_lists(&player) == Some(true) {
                continue;
            }
            actions.extend(self.offer(member, player, now));
            open -= 1;
        }
        if self.waitlist.queue.len() != before {
            actions.extend(self.queue_changed(now));
            actions.extend(self.redraw_panels(|area| area == Area::Joining));
        }
        actions
    }

    fn offer(&mut self, member: NonZeroU64, player: String, now: Instant) -> Vec<Action> {
        self.invite_on_own(&player);
        let held = Held {
            member,
            player,
            uuid: None,
            until: now + OFFER_TIME,
            dm: None,
        };
        let ends = self.offer_end(&held);
        let guild = self.bridge_account.guild().unwrap_or("the guild");
        let sections = vec![
            format!("## 🎟️ A slot is yours\nA slot in **{guild}** is free for you until {ends}."),
            format!(
                "Hybridge invited **{}** to the guild. Accept the invite in the game within 5 minutes after you come online, or run `/guild join {guild}`.",
                held.player
            ),
            "Press **Later** to go back to the end of the waitlist, or **No thanks** to leave it."
                .into(),
        ];
        let audit = format!("Offered <@{member}> ({}) a slot until {ends}.", held.player);
        let player = held.player.clone();
        self.waitlist.offers.push(held);
        let mut actions = vec![
            Action::DirectMessage {
                member,
                card: Card::new(GREEN, Some(&player), sections, offer_buttons()),
            },
            Action::audit(result_embed("Waitlist", &audit, GREEN)),
        ];
        actions.extend(self.find_uuid(&player, UuidUse::Offer(member), now));
        actions
    }

    // The offer holds the slot either way, so the officers can reach the player another way.
    pub(super) fn invite_failed(&self, player: &str, why: &str, color: u32) -> Vec<Action> {
        let Some(index) = self.offer_of(player, None) else {
            return vec![];
        };
        let offer = &self.waitlist.offers[index];
        let text = format!(
            "Hybridge could not invite {player} for their waitlist offer. {why} The offer still holds the slot until {}.",
            self.offer_end(offer)
        );
        vec![Action::alert(alert(text, color))]
    }

    pub(super) fn offer_dm_sent(
        &mut self,
        member: NonZeroU64,
        message: Option<MessageRef>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(index) = self.waitlist.offer_index(member) else {
            return vec![];
        };
        if message.is_some() {
            self.waitlist.offers[index].dm = message;
            return vec![self.save_waitlist(now)];
        }
        let offer = &self.waitlist.offers[index];
        let text = format!(
            "Hybridge could not send <@{member}> a DM about their waitlist offer. Tell them that {} has a slot until {}.",
            offer.player,
            self.offer_end(offer)
        );
        vec![Action::alert(alert(text, RED))]
    }

    pub(super) fn offer_pressed(
        &mut self,
        press: ButtonPress,
        action: &str,
        now: Instant,
    ) -> Vec<Action> {
        let member = press.user;
        let respond = |response| Action::Respond {
            interaction: press.interaction.clone(),
            response,
        };
        let reply = |text: &str, color| {
            respond(Response::Embed {
                embed: result_embed("Waitlist", text, color),
                ephemeral: true,
            })
        };
        let Some(index) = self.waitlist.offer_index(member) else {
            return vec![reply("You have no offer now.", RED)];
        };
        let player = self.waitlist.offers[index].player.clone();
        let update = |text: &str| {
            respond(Response::UpdateCard(offer_card(
                &player,
                text,
                GREEN,
                Vec::new(),
            )))
        };
        let mut actions = match action {
            "invite" => {
                self.invite_on_own(&player);
                let text = format!(
                    "Hybridge invited {player} again. Accept the invite in the game within 5 minutes after you come online."
                );
                return vec![reply(&text, GREEN)];
            }
            "later" => {
                let ended = self.end_offer(index, "they pressed Later");
                self.waitlist.queue.push(member);
                let text = format!(
                    "You are back on the waitlist at number {}.",
                    self.waitlist.queue.len()
                );
                let mut actions = vec![update(&text), ended];
                actions.extend(self.queue_changed(now));
                actions
            }
            "decline" => {
                let ended = self.end_offer(index, "they pressed No thanks");
                vec![
                    update("You left the waitlist."),
                    ended,
                    self.save_waitlist(now),
                ]
            }
            _ => return vec![],
        };
        actions.extend(self.redraw_panels(|area| area == Area::Joining));
        self.check_slots(now);
        actions
    }

    // The offer holder joined the guild, through the invite or a join request.
    pub(super) fn offer_joined(
        &mut self,
        player: &str,
        uuid: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        let Some(index) = self.offer_of(player, uuid) else {
            return vec![];
        };
        let ended = self.end_offer(index, "they joined the guild");
        let mut actions = vec![ended, self.save_waitlist(now)];
        actions.extend(self.redraw_panels(|area| area == Area::Joining));
        actions
    }

    fn expire_offers(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        while let Some(index) = self
            .waitlist
            .offers
            .iter()
            .position(|offer| now >= offer.until)
        {
            let offer = &self.waitlist.offers[index];
            if let Some(message) = offer.dm {
                actions.push(Action::EditMessage {
                    message,
                    card: offer_card(
                        &offer.player,
                        "The offer ended, because 24 hours passed. Press Join on the sign-up message to wait for a slot again.",
                        RED,
                        offer_buttons(),
                    ),
                    enabled: false,
                });
            }
            actions.push(self.end_offer(index, "24 hours passed"));
        }
        if !actions.is_empty() {
            actions.push(self.save_waitlist(now));
            actions.extend(self.redraw_panels(|area| area == Area::Joining));
            self.check_slots(now);
        }
        actions
    }

    fn end_offer(&mut self, index: usize, how: &str) -> Action {
        let offer = self.waitlist.offers.remove(index);
        let text = format!(
            "The offer of <@{}> ({}) ended, because {how}.",
            offer.member, offer.player
        );
        Action::audit(result_embed("Waitlist", &text, YELLOW))
    }

    pub(super) fn offer_lines(&self) -> Vec<String> {
        self.waitlist
            .offers
            .iter()
            .map(|offer| {
                format!(
                    "<@{}> · {} · offer ends <t:{}:R>",
                    offer.member,
                    escaped(&offer.player),
                    unix(self.wall_time(offer.until))
                )
            })
            .collect()
    }
}
