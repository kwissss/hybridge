// The lifecycle of a post that stands in a channel that an admin sets, such as the link message.
// The bridge keeps one such post for each feature, moves it with the channel, and posts it again
// when somebody deletes it.
use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{RED, YELLOW};
use super::editable_post::EditablePost;
use super::link_message::LinkMessage;
use super::log_entry::LogEntry;
use super::posts::Owner;
use super::setting::Settings;
use super::waitlist::Waitlist;
use super::{Action, AlertKind, Card, Core, Mark, MessageRef, Post, PostOutcome};

// What a feature adds to the lifecycle of its post.
pub(super) trait StandingFeature {
    const ICON: Mark;
    // Each alert about the post, with its header.
    const NOT_POSTED: (AlertKind, &'static str);
    const WITHOUT_ID: (AlertKind, &'static str);

    fn standing(core: &mut Core) -> &mut StandingPost;

    fn channel(settings: &Settings) -> Option<NonZeroU64>;

    fn owner(core: &Core, channel: NonZeroU64) -> Owner;

    // The card that the post shows from now on.
    fn card(core: &mut Core) -> Card;

    fn closed_card() -> Card;

    fn save(core: &mut Core, now: Instant) -> Vec<Action>;
}

#[derive(Default)]
pub(super) struct StandingPost {
    placed: Option<Placed>,
    // The post waits for Discord to tell whether the bot can post in the channel.
    waits: bool,
}

struct Placed {
    channel: NonZeroU64,
    post: EditablePost,
    // The channel was out of reach since the last edit, so edits were left out and the bot saw no
    // delete. The post gets an edit once the access is back, and an edit that finds no message
    // brings a new post. A post from the store counts too, because the access can go and come
    // back while the bridge is stopped.
    edit_due: bool,
}

impl StandingPost {
    pub(super) fn new(stored: Option<MessageRef>) -> Self {
        Self {
            placed: stored.map(|message| Placed {
                channel: message.channel,
                post: EditablePost::from_store(message),
                edit_due: true,
            }),
            waits: false,
        }
    }

    // Also while the post is on its way.
    pub(super) fn channel(&self) -> Option<NonZeroU64> {
        self.placed.as_ref().map(|placed| placed.channel)
    }

    pub(super) fn message(&self) -> Option<MessageRef> {
        self.placed.as_ref()?.post.message()
    }

    // An edit that goes out at once, also before the access is known. An edit that is due stays
    // due, because `within_access` can drop this one.
    pub(super) fn edit(&mut self, card: Card) -> Option<Action> {
        self.placed.as_mut()?.post.edit(card)
    }
}

impl Core {
    // A message that went missing, such as after a failed post, comes back at start.
    pub(super) fn start_standing<F: StandingFeature>(&mut self, now: Instant) -> Vec<Action> {
        match (F::channel(&self.settings), F::standing(self).channel()) {
            (Some(channel), Some(posted)) if posted == channel => vec![],
            _ => self.move_standing::<F>(now),
        }
    }

    pub(super) fn move_standing<F: StandingFeature>(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.forget_standing::<F>(true, now);
        let known = self.access().known();
        F::standing(self).waits = !known;
        let channel = F::channel(&self.settings);
        let Some(channel) = channel.filter(|&channel| known && self.access().can_post(channel))
        else {
            return actions;
        };
        let card = F::card(self);
        let owner = F::owner(self, channel);
        let (tag, post) = self.posts.post(owner, Post::Card { channel, card });
        F::standing(self).placed = Some(Placed {
            channel,
            post: EditablePost::new(tag),
            edit_due: false,
        });
        actions.push(post);
        actions
    }

    // Only a bot that is still on the server of the message can close it. A message that is still
    // on its way closes once Discord names it.
    pub(super) fn forget_standing<F: StandingFeature>(
        &mut self,
        close: bool,
        now: Instant,
    ) -> Vec<Action> {
        let Some(placed) = F::standing(self).placed.take() else {
            return vec![];
        };
        let Some(closed) = placed.post.end(F::closed_card(), &mut self.posts) else {
            return vec![];
        };
        let mut actions: Vec<Action> = close.then_some(closed).into_iter().collect();
        actions.extend(F::save(self, now));
        actions
    }

    pub(super) fn standing_deleted<F: StandingFeature>(
        &mut self,
        messages: &[NonZeroU64],
        now: Instant,
    ) -> Vec<Action> {
        let placed = &mut F::standing(self).placed;
        if (placed.take_if(|placed| placed.post.is_one_of(messages))).is_none() {
            return vec![];
        }
        let mut actions = F::save(self, now);
        actions.extend(self.move_standing::<F>(now));
        actions
    }

    // Another channel ends the post before Discord names it, so this post is the current one.
    pub(super) fn standing_posted<F: StandingFeature>(
        &mut self,
        channel: NonZeroU64,
        outcome: PostOutcome,
        now: Instant,
    ) -> Vec<Action> {
        let standing = F::standing(self);
        if let Some(message) = outcome.message() {
            if let Some(placed) = &mut standing.placed {
                // The feature asks `edit_standing` for the edit that a late change needs.
                placed.post.named(message);
            }
            return F::save(self, now);
        }
        standing.placed = None;
        let ((kind, header), icon, color, to_do) = match outcome {
            PostOutcome::WithoutId => (
                F::WITHOUT_ID,
                F::ICON,
                YELLOW,
                "Delete the message. Hybridge posts a new one at the next restart.",
            ),
            _ => (
                F::NOT_POSTED,
                Mark::Error,
                RED,
                "Check that the bot can view and post in that channel.",
            ),
        };
        let entry = LogEntry::new(icon, header, color)
            .fact("Channel", format!("<#{channel}>"))
            .fact("What to do", to_do);
        vec![Action::alert(kind, entry)]
    }

    pub(super) fn standing_access<F: StandingFeature>(&mut self, now: Instant) -> Vec<Action> {
        if !F::standing(self).waits || !self.access().known() {
            return vec![];
        }
        self.move_standing::<F>(now)
    }

    // The edit with the current card, if the feature's card changed or the bot reaches the channel
    // again. A post on its way gets it after Discord names it.
    pub(super) fn edit_standing<F: StandingFeature>(&mut self, changed: bool) -> Option<Action> {
        let placed = F::standing(self).placed.as_ref()?;
        let wanted = changed || placed.edit_due;
        let message = placed.post.message()?;
        if !wanted || !self.access().can_post_known(message.channel) {
            return None;
        }
        let card = F::card(self);
        let placed = F::standing(self).placed.as_mut()?;
        placed.edit_due = false;
        placed.post.edit(card)
    }

    // After every event, because a removal from the server takes the access away without an
    // `Event::BotAccess`.
    pub(super) fn note_lost_access(&mut self) {
        self.note_lost_access_of::<Waitlist>();
        self.note_lost_access_of::<LinkMessage>();
    }

    fn note_lost_access_of<F: StandingFeature>(&mut self) {
        let Some(channel) = F::standing(self).channel() else {
            return;
        };
        let reached = self.access().can_post_known(channel);
        if let Some(placed) = &mut F::standing(self).placed {
            placed.edit_due |= !reached;
        }
    }
}
