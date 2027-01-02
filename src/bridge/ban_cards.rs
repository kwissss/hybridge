use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::bans::Ban;
use super::cards::{GREEN, YELLOW, unix};
use super::commands::{ModerationCommand, kick};
use super::discord_text::OutsideText;
use super::editable_post::EditablePost;
use super::limits::DailyLimit;
use super::member_list::Membership;
use super::officer_actions::{Asker, OfficerAction};
use super::officer_answers::reason_fact;
use super::officer_replies::Reply;
use super::posts::Owner;
use super::{
    Action, Button, ButtonKind, Card, Core, MessageRef, Part, PlayerUuid, Post, PostOutcome, Press,
    Response,
};

const KICK: &str = "ban-kick:";
// The wait before the next try of a card that Discord refused.
const TRY_AGAIN: Duration = Duration::from_secs(3600);
const CARD_ENDED: &str = "This card ended. If the player is still in the guild, use `/kick`.";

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

fn banned_by(ban: &Ban) -> String {
    format!("-# Banned by <@{}> <t:{}:R>", ban.officer, unix(ban.at))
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
    // The players whose card Discord refused, with the time of the next try.
    refused: Vec<(Instant, PlayerUuid)>,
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
                    post: EditablePost::from_store(post),
                })
                .collect(),
            refused: Vec::new(),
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
        let kick = matches!(action.definition.limit, Some(DailyLimit::Kick));
        if let Some(uuid) = action.player_uuid().filter(|_| kick) {
            self.ban_card_due(uuid);
        }
    }

    pub(super) fn ban_card_due(&mut self, uuid: PlayerUuid) {
        let cards = &mut self.ban_cards;
        cards.refused.retain(|(_, refused)| *refused != uuid);
        if !cards.due.contains(&uuid) && !cards.posted.iter().any(|card| card.uuid == uuid) {
            cards.due.push(uuid);
        }
    }

    pub(super) fn ban_cards_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.end_ban_cards();
        let (bans, refused) = (&self.bans, &mut self.ban_cards.refused);
        refused.retain(|(_, uuid)| bans.left_to_officer(*uuid).is_some());
        let again: Vec<_> = refused.extract_if(.., |(at, _)| now >= *at).collect();
        for (_, uuid) in again {
            self.ban_card_due(uuid);
        }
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
            Some(ban) => format!(
                "### {name} is no longer in the guild\n**Reason for the ban** · {}\n{}",
                OutsideText::from(&ban.reason),
                banned_by(ban)
            ),
            None => format!("### The ban of {name} ended"),
        };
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
                response: Response::PrivateCard(self.refusal(CARD_ENDED)),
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
        outcome: PostOutcome,
        now: Instant,
    ) -> Vec<Action> {
        let posted = &mut self.ban_cards.posted;
        let Some(message) = outcome.message() else {
            posted.retain(|card| card.uuid != uuid);
            if outcome == PostOutcome::Failed {
                self.ban_cards.refused.push((now + TRY_AGAIN, uuid));
            }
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
            "### {} is banned but still in the guild\n{}\n{}",
            self.shown_name(&ban.uuid),
            reason_fact(&ban.reason),
            banned_by(ban)
        );
        let kick = Button {
            id: format!("{KICK}{}", ban.uuid),
            label: "Kick",
            kind: ButtonKind::Red,
            emoji: None,
            disabled: false,
        };
        Card::in_depth(YELLOW, Some(ban.uuid), vec![text], vec![kick])
    }
}
