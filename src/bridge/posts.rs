use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::blank_marks::BlankMarkPost;
use super::chat_posts::ChatPost;
use super::chat_posts::{LinePost, WebhookRefusal};
use super::link_message::LinkMessage;
use super::{Action, Card, Core, PlayerUuid, PostOutcome, Stage};

// The core makes it, and Event::Posted carries it back with the message ID.
// The default tag is never a real one, so tests can leave the tag out.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PostTag(u64);

#[derive(Debug, PartialEq)]
pub enum Post {
    Card { channel: NonZeroU64, card: Card },
    Dm { member: NonZeroU64, card: Card },
    // Relayed lines posted as the player.
    Chat(ChatPost),
}

// The feature that gets the message ID of its post, by its own key.
pub(super) enum Owner {
    JoinCard,
    // By its channel, with the number of players that its card shows.
    SignUp(NonZeroU64, usize),
    // By its channel.
    LinkMessage(NonZeroU64),
    // By the ID of the interaction that asked.
    Approval(NonZeroU64),
    BanCard(PlayerUuid),
    Offer,
    Invitation,
    GroupedNotices,
    RankGrace,
    Chat(LinePost),
    BlankMark(BlankMarkPost),
    // The card of a competition's stage, by the ID of the competition.
    Competition(u64, Stage),
}

enum Waiting {
    Owner(Owner),
    // The post ended before Discord named its message, so it gets this card then.
    Ended(Card),
}

#[derive(Default)]
pub struct Posts {
    next: u64,
    waiting: HashMap<PostTag, Waiting>,
}

impl Posts {
    pub(super) fn post(&mut self, owner: Owner, post: Post) -> (PostTag, Action) {
        let tag = self.tag(owner);
        (tag, Action::Post { tag, post })
    }

    pub(super) fn tag(&mut self, owner: Owner) -> PostTag {
        self.next += 1;
        let tag = PostTag(self.next);
        self.waiting.insert(tag, Waiting::Owner(owner));
        tag
    }

    pub(super) fn ended(&mut self, tag: PostTag, card: Card) {
        self.waiting.insert(tag, Waiting::Ended(card));
    }

    pub(super) fn blank_marked(&mut self, tag: PostTag, blank: BlankMarkPost) {
        if let Some(Waiting::Owner(Owner::Chat(line))) = self.waiting.get_mut(&tag) {
            line.blank = Some(blank);
        }
    }

    // The chat posts that wait for their message ID.
    pub(super) fn line_posts(&mut self) -> impl Iterator<Item = &mut LinePost> {
        self.waiting
            .values_mut()
            .filter_map(|waiting| match waiting {
                Waiting::Owner(Owner::Chat(line)) => Some(line),
                _ => None,
            })
    }
}

impl Core {
    pub(super) fn post_card(&self, channel: NonZeroU64, card: Card) -> Vec<Action> {
        self.post_where_allowed(channel, Action::PostCard { channel, card })
    }

    pub(super) fn post_where_allowed(&self, channel: NonZeroU64, post: Action) -> Vec<Action> {
        if !self.access().can_post(channel) {
            return vec![];
        }
        vec![post]
    }

    pub(super) fn posted(
        &mut self,
        tag: PostTag,
        outcome: PostOutcome,
        now: Instant,
    ) -> Vec<Action> {
        let Some(waiting) = self.posts.waiting.remove(&tag) else {
            return vec![];
        };
        let message = outcome.message();
        if matches!(waiting, Waiting::Ended(_)) {
            self.join_cards.ended_named(tag, message);
        }
        match (waiting, message) {
            (Waiting::Ended(card), Some(message)) => vec![Action::EditMessage {
                message,
                card,
                enabled: false,
                pings: Vec::new(),
            }],
            (Waiting::Ended(_), None) => vec![],
            (Waiting::Owner(Owner::JoinCard), message) => self.join_card_posted(tag, message),
            (Waiting::Owner(Owner::SignUp(channel, shown)), _) => {
                self.sign_up_posted(channel, shown, outcome, now)
            }
            (Waiting::Owner(Owner::LinkMessage(channel)), _) => {
                self.standing_posted::<LinkMessage>(channel, outcome, now)
            }
            (Waiting::Owner(Owner::Approval(request)), message) => {
                self.approval_posted(request, message)
            }
            (Waiting::Owner(Owner::BanCard(uuid)), message) => self.ban_card_posted(uuid, message),
            (Waiting::Owner(Owner::Offer), _) => self.offer_dm_sent(tag, outcome, now),
            (Waiting::Owner(Owner::Invitation), message) => {
                self.invitation_posted(tag, message).into_iter().collect()
            }
            (Waiting::Owner(Owner::GroupedNotices), message) => {
                self.grouped_notices_posted(tag, message)
            }
            (Waiting::Owner(Owner::RankGrace), _) => {
                self.grace_dm_sent(tag, outcome);
                vec![]
            }
            (Waiting::Owner(Owner::Chat(line)), _) => self.chat_posted(line, outcome, now),
            (Waiting::Owner(Owner::BlankMark(post)), message) => {
                self.blank_mark_posted(post, message, now)
            }
            (Waiting::Owner(Owner::Competition(id, stage)), _) => {
                self.competition_posted(id, stage, outcome)
            }
        }
    }

    // Only a chat post goes through a webhook, which Discord can refuse.
    pub(super) fn post_refused(
        &mut self,
        tag: PostTag,
        refusal: WebhookRefusal,
        now: Instant,
    ) -> Vec<Action> {
        match self.posts.waiting.remove(&tag) {
            Some(Waiting::Owner(Owner::Chat(line))) => self.webhook_refused(line, refusal, now),
            _ => vec![],
        }
    }
}
