use std::num::NonZeroU64;
use std::time::Instant;

use super::bans::Ban;
use super::cards::{GREEN, YELLOW};
use super::commands::{ModerationCommand, failure_card, kick};
use super::discord_text::OutsideText;
use super::editable_post::EditablePost;
use super::limits::DailyLimit;
use super::member_list::Membership;
use super::officer_actions::{Asker, OfficerAction};
use super::officer_replies::Reply;
use super::posts::Owner;
use super::{Action, Button, Card, Core, MessageRef, Part, PlayerUuid, Post, Press, Response};

const KICK: &str = "ban-kick:";
const TITLE: &str = "Banned player";
const CARD_ENDED: &str = "This card ended. If the player is still in the guild, use /kick.";

pub(super) fn ban_kick_button(id: &str) -> Option<PlayerUuid> {
    PlayerUuid::parse(id.strip_prefix(KICK)?)
}

// The card about a banned player who is still in the guild, as the store keeps it, so that it ends
// after a restart too.
#[derive(Debug, Clone, PartialEq)]
pub struct BanCard {
    pub uuid: PlayerUuid,
    pub post: MessageRef,
}

struct Posted {
    uuid: PlayerUuid,
    post: EditablePost,
}

#[derive(Default)]
pub struct BanCards {
    posted: Vec<Posted>,
    // Bans left to an officer that need a card, until the member list shows the player and a
    // channel can take the card.
    due: Vec<PlayerUuid>,
    // The same, for a kick that went out before the connection ended. It can have run, which only
    // the member list of the next login shows.
    unanswered: Vec<PlayerUuid>,
}

impl BanCards {
    // The questions about the kicks ended with the restart.
    pub fn new(kept: Vec<BanCard>, bans: &[Ban]) -> Self {
        let without_card =
            |ban: &&Ban| ban.left_to_officer && !kept.iter().any(|card| card.uuid == ban.uuid);
        Self {
            due: (bans.iter().filter(without_card))
                .map(|ban| ban.uuid)
                .collect(),
            unanswered: Vec::new(),
            posted: kept
                .into_iter()
                .map(|BanCard { uuid, post }| Posted {
                    uuid,
                    post: EditablePost::from_store(post),
                })
                .collect(),
        }
    }

    fn save(&self) -> Action {
        let cards = self.posted.iter().filter_map(|card| {
            let post = card.post.message()?;
            Some(BanCard {
                uuid: card.uuid,
                post,
            })
        });
        Action::Save(Part::BanCards(cards.collect()))
    }
}

impl Core {
    // The action did not succeed in the game, and nobody cancelled, denied, or refused it on
    // Discord. If it was a kick, its player may be banned and stay in the guild.
    pub(super) fn left_open(&mut self, action: &OfficerAction) {
        if let Some(uuid) = self.needs_ban_card(action) {
            self.ban_cards.due.push(uuid);
        }
    }

    pub(super) fn left_unanswered(&mut self, action: &OfficerAction) {
        if let Some(uuid) = self.needs_ban_card(action) {
            self.ban_cards.unanswered.push(uuid);
        }
    }

    fn needs_ban_card(&self, action: &OfficerAction) -> Option<PlayerUuid> {
        let kick = matches!(action.definition.limit, Some(DailyLimit::Kick));
        let uuid = action.player_uuid().filter(|_| kick)?;
        let cards = &self.ban_cards;
        let waits = cards.due.contains(&uuid) || cards.unanswered.contains(&uuid);
        let has_card = waits || cards.posted.iter().any(|card| card.uuid == uuid);
        (!has_card).then_some(uuid)
    }

    pub(super) fn ban_cards_tick(&mut self) -> Vec<Action> {
        let mut actions = self.end_ban_cards();
        actions.extend(self.post_due_ban_cards());
        actions
    }

    // Whatever ended the ban, or showed the player outside the guild, ends the card here.
    fn end_ban_cards(&mut self) -> Vec<Action> {
        let bans = &self.bans;
        let over = |card: &mut Posted| bans.left_to_officer(card.uuid).is_none();
        let ended: Vec<Posted> = (self.ban_cards.posted).extract_if(.., over).collect();
        let mut actions = Vec::new();
        for Posted { uuid, post } in ended {
            let card = self.ended_ban_card(uuid);
            actions.extend(post.end(card, &mut self.posts));
        }
        if !actions.is_empty() {
            actions.push(self.ban_cards.save());
        }
        actions
    }

    fn ended_ban_card(&self, uuid: PlayerUuid) -> Card {
        let name = self.shown_name(&uuid);
        let text = match self.bans.of(uuid) {
            Some(_) => format!("**{name}** is no longer in the guild."),
            None => format!("The ban of **{name}** ended."),
        };
        let text = format!("**{TITLE}**\n{text}");
        Card::in_depth(GREEN, Some(uuid), vec![text], Vec::new())
    }

    // The button is on a message that the officers share, so it runs /kick as whoever presses.
    pub(super) fn ban_kick_pressed(
        &mut self,
        press: Press,
        uuid: PlayerUuid,
        now: Instant,
    ) -> Vec<Action> {
        let Some(ban) = self.bans.left_to_officer(uuid) else {
            return vec![Action::Respond {
                interaction: press.interaction,
                response: Response::UpdateCard(failure_card(TITLE, CARD_ENDED)),
            }];
        };
        let kick = ModerationCommand {
            definition: &kick::KICK,
            arguments: vec![self.shown_name(&uuid).plain().into(), ban.reason.clone()],
            player: Some(uuid),
            asker: Asker::command(press.user, press.name, press.roles),
            reply: Reply::New(press.interaction),
            names: None,
        };
        self.start_officer_action(kick, now)
    }

    pub(super) fn ban_card_posted(
        &mut self,
        uuid: PlayerUuid,
        message: Option<MessageRef>,
    ) -> Vec<Action> {
        let posted = &mut self.ban_cards.posted;
        let Some(message) = message else {
            posted.retain(|card| card.uuid != uuid);
            return vec![];
        };
        let card = posted.iter_mut().find(|card| card.uuid == uuid);
        let edit = card.and_then(|card| card.post.named(message));
        edit.into_iter().chain([self.ban_cards.save()]).collect()
    }

    pub(super) fn ban_cards_deleted(&mut self, messages: &[NonZeroU64]) -> Vec<Action> {
        let deleted = |card: &mut Posted| card.post.is_one_of(messages);
        let deleted = self.ban_cards.posted.extract_if(.., deleted).count();
        if deleted == 0 {
            return vec![];
        }
        vec![self.ban_cards.save()]
    }

    fn post_due_ban_cards(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.connections.minecraft() {
            let unanswered = std::mem::take(&mut self.ban_cards.unanswered);
            self.ban_cards.due.extend(unanswered);
        }
        // Until a list counts, the kept members do not show who is in the guild.
        if self.guild_unconfirmed() || self.bridge_account.outside_guild() {
            return actions;
        }
        for uuid in std::mem::take(&mut self.ban_cards.due) {
            let Some(ban) = self.bans.left_to_officer(uuid) else {
                continue;
            };
            let channel = (self.access().officer_or_log_channel())
                .filter(|_| self.membership(uuid) == Membership::In);
            let Some(channel) = channel else {
                self.ban_cards.due.push(uuid);
                continue;
            };
            let card = self.ban_card(ban);
            let post = Post::Card { channel, card };
            let (tag, post) = self.posts.post(Owner::BanCard(uuid), post);
            self.ban_cards.posted.push(Posted {
                uuid,
                post: EditablePost::new(tag),
            });
            actions.push(post);
        }
        actions
    }

    fn ban_card(&self, ban: &Ban) -> Card {
        let text = format!(
            "**{TITLE}**\n**{}** is banned but still in the guild.\nBanned by <@{}>. Reason: {}",
            self.shown_name(&ban.uuid),
            ban.officer,
            OutsideText::from(&ban.reason)
        );
        let kick = Button {
            id: format!("{KICK}{}", ban.uuid),
            label: "Kick",
            danger: true,
            emoji: None,
            disabled: false,
        };
        Card::in_depth(YELLOW, Some(ban.uuid), vec![text], vec![kick])
    }
}
