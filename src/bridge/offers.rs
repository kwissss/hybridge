use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::bans::unix;
use super::commands::result_embed;
use super::embeds::{GREEN, RED, YELLOW, alert};
use super::panel_pages::Area;
use super::{Action, Button, ButtonPress, Core, MessageRef, Response};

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
    pub left: Duration,
    // The DM about the offer, once Discord took it.
    pub dm: Option<MessageRef>,
}

pub(super) struct Held {
    pub(super) member: NonZeroU64,
    pub(super) player: String,
    pub(super) until: Instant,
    dm: Option<MessageRef>,
}

impl Held {
    pub(super) fn stored(&self, now: Instant) -> Offer {
        Offer {
            member: self.member,
            player: self.player.clone(),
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

// Hypixel's guild info has a line such as "Members: 124/125".
fn free_slots(lines: &[&str]) -> Option<usize> {
    lines.iter().find_map(|line| {
        let (members, most) = line.strip_prefix("Members: ")?.split_once('/')?;
        let most: usize = most.trim().parse().ok()?;
        Some(most.saturating_sub(members.trim().parse().ok()?))
    })
}

impl Core {
    pub(super) fn start_offers(&mut self, now: Instant) {
        for offer in std::mem::take(&mut self.waitlist.pending) {
            self.waitlist.offers.push(Held {
                member: offer.member,
                player: offer.player,
                until: now + offer.left,
                dm: offer.dm,
            });
        }
    }

    pub(super) fn offer_of(&self, player: &str) -> Option<&Held> {
        self.waitlist
            .offers
            .iter()
            .find(|offer| offer.player.eq_ignore_ascii_case(player))
    }

    fn offer_end(&self, offer: &Held) -> String {
        format!("<t:{}:f>", unix(self.wall_time(offer.until)))
    }

    // The guild info shows the free slots. One read at a time, and only while someone waits.
    pub(super) fn check_slots(&mut self, now: Instant) {
        if !self.waitlist_open() || self.waitlist.queue.is_empty() || self.waitlist.checking {
            return;
        }
        self.waitlist.checking = true;
        self.waitlist.last_check = Some(now);
        self.query_slots();
    }

    // A leave or a kick frees a slot.
    pub(super) fn slot_freed(&mut self, text: &str, now: Instant) {
        if text.ends_with(" left the guild!") || text.contains(" was kicked from the guild by ") {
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
        let Some(free) = free_slots(lines) else {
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
                .map(|link| link.minecraft.clone())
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
            until: now + OFFER_TIME,
            dm: None,
        };
        let ends = self.offer_end(&held);
        let guild = self.bridge_account.guild().unwrap_or("the guild");
        let text = format!(
            "A slot in **{guild}** is free for you until {ends}.\n\nHybridge invited **{}** to the guild. Accept the invite in the game within 5 minutes after you come online, or run `/guild join {guild}`.\n\nPress **Later** to go back to the end of the waitlist, or **No thanks** to leave it.",
            held.player
        );
        let audit = format!("Offered <@{member}> ({}) a slot until {ends}.", held.player);
        self.waitlist.offers.push(held);
        vec![
            Action::DirectMessage {
                member,
                embed: result_embed("Waitlist", &text, GREEN),
                buttons: offer_buttons(),
            },
            Action::audit(result_embed("Waitlist", &audit, GREEN)),
        ]
    }

    // The offer holds the slot either way, so the officers can reach the player another way.
    pub(super) fn invite_failed(&self, player: &str, why: &str, color: u32) -> Vec<Action> {
        let Some(offer) = self.offer_of(player) else {
            return vec![];
        };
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
        let Some(index) = self
            .waitlist
            .offers
            .iter()
            .position(|offer| offer.member == member)
        else {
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
        let Some(index) = self
            .waitlist
            .offers
            .iter()
            .position(|offer| offer.member == member)
        else {
            return vec![reply("You have no offer now.", RED)];
        };
        let player = self.waitlist.offers[index].player.clone();
        let update = |text: &str| {
            respond(Response::Update {
                embed: result_embed("Waitlist", text, GREEN),
            })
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
    pub(super) fn offer_joined(&mut self, text: &str, player: &str, now: Instant) -> Vec<Action> {
        if !text.ends_with(" joined the guild!") {
            return vec![];
        }
        let Some(index) = self
            .waitlist
            .offers
            .iter()
            .position(|offer| offer.player.eq_ignore_ascii_case(player))
        else {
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
            if let Some(message) = self.waitlist.offers[index].dm {
                actions.push(Action::EditMessage {
                    message,
                    embed: result_embed(
                        "Waitlist",
                        "The offer ended, because 24 hours passed. Press Join on the sign-up message to wait for a slot again.",
                        RED,
                    ),
                    buttons: offer_buttons(),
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

    // The offers on the Joining page, with the end of each.
    pub(super) fn offer_lines(&self) -> Vec<String> {
        self.waitlist
            .offers
            .iter()
            .map(|offer| {
                format!(
                    "<@{}> · {} · offer ends <t:{}:R>",
                    offer.member,
                    offer.player.replace('_', "\\_"),
                    unix(self.wall_time(offer.until))
                )
            })
            .collect()
    }
}
