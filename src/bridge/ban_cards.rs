use std::num::NonZeroU64;
use std::time::Instant;

use super::bans::Ban;
use super::cards::{GREEN, YELLOW};
use super::commands::{ModerationCommand, failure_card, guild};
use super::discord_text::OutsideText;
use super::limits::DailyLimit;
use super::member_list::Membership;
use super::officer_actions::{Asker, OfficerAction};
use super::officer_replies::Reply;
use super::posts::Owner;
use super::{
    Action, Button, Card, Core, MessageRef, Part, PlayerUuid, Post, PostTag, Press, Response,
};

const KICK: &str = "ban-kick:";
const TITLE: &str = "Banned player";
const CARD_ENDED: &str = "This card ended. If the player is still in the guild, use /kick.";

pub(super) fn ban_kick_button(id: &str) -> Option<PlayerUuid> {
    PlayerUuid::parse(id.strip_prefix(KICK)?)
}

// A ban card as the store keeps it, so that it ends after a restart too.
#[derive(Debug, Clone, PartialEq)]
pub struct BanCard {
    pub uuid: PlayerUuid,
    pub post: MessageRef,
}

struct Posted {
    uuid: PlayerUuid,
    at: PostedAt,
}

enum PostedAt {
    // Until Discord names the message of the post.
    Tag(PostTag),
    Message(MessageRef),
}

#[derive(Default)]
pub struct BanCards {
    posted: Vec<Posted>,
    // Bans left to an officer that need a card, until the member list shows the player and a
    // channel can take the card.
    due: Vec<PlayerUuid>,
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
            posted: kept
                .into_iter()
                .map(|BanCard { uuid, post }| Posted {
                    uuid,
                    at: PostedAt::Message(post),
                })
                .collect(),
        }
    }

    fn save(&self) -> Action {
        let cards = self.posted.iter().filter_map(|card| match card.at {
            PostedAt::Tag(_) => None,
            PostedAt::Message(post) => Some(BanCard {
                uuid: card.uuid,
                post,
            }),
        });
        Action::Save(Part::BanCards(cards.collect()))
    }
}

impl Core {
    // The action did not succeed in the game, and nobody cancelled, denied, or refused it on
    // Discord. If it was a kick, its player may be banned and stay in the guild.
    pub(super) fn left_open(&mut self, action: &OfficerAction) {
        let kick = matches!(action.definition.limit, Some(DailyLimit::Kick));
        let Some(uuid) = action.player_uuid().filter(|_| kick) else {
            return;
        };
        let cards = &mut self.ban_cards;
        if !cards.due.contains(&uuid) && !cards.posted.iter().any(|card| card.uuid == uuid) {
            cards.due.push(uuid);
        }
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
        for Posted { uuid, at } in ended {
            let card = self.ended_ban_card(uuid);
            match at {
                PostedAt::Message(message) => actions.push(Action::EditMessage {
                    message,
                    card,
                    enabled: false,
                    pings: Vec::new(),
                }),
                PostedAt::Tag(tag) => self.posts.ended(tag, card),
            }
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
            definition: &guild::KICK,
            arguments: vec![self.shown_name(&uuid).plain().into(), ban.reason.clone()],
            asker: Asker::command(press.user, press.name, press.roles),
            reply: Reply::New(press.interaction),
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
        if let Some(card) = posted.iter_mut().find(|card| card.uuid == uuid) {
            card.at = PostedAt::Message(message);
        }
        vec![self.ban_cards.save()]
    }

    pub(super) fn ban_cards_deleted(&mut self, messages: &[NonZeroU64]) -> Vec<Action> {
        let deleted = |card: &mut Posted| match card.at {
            PostedAt::Tag(_) => false,
            PostedAt::Message(post) => messages.contains(&post.message),
        };
        let deleted = self.ban_cards.posted.extract_if(.., deleted).count();
        if deleted == 0 {
            return vec![];
        }
        vec![self.ban_cards.save()]
    }

    fn post_due_ban_cards(&mut self) -> Vec<Action> {
        let mut actions = Vec::new();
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
                at: PostedAt::Tag(tag),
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
