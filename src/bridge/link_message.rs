use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{GREEN, RED, YELLOW, alert};
use super::editable_post::EditablePost;
use super::posts::Owner;
use super::{
    Action, AlertKind, Button, Card, Core, MessageRef, Part, Post, PostOutcome, Press, Requester,
    Response,
};

const LINK_MESSAGE: &str = "link-message:";

// What a button of the link message does, or the form that one opens.
pub(super) fn link_message_button(id: &str) -> Option<&str> {
    id.strip_prefix(LINK_MESSAGE)
}

// The post in the link channel where a member links their account.
pub(super) struct LinkMessage {
    post: Option<LinkPost>,
    // The post waits for Discord to tell whether the bot can post in the channel.
    waits: bool,
}

struct LinkPost {
    channel: NonZeroU64,
    post: EditablePost,
}

impl LinkMessage {
    pub(super) fn new(stored: Option<MessageRef>) -> Self {
        Self {
            post: stored.map(|message| LinkPost {
                channel: message.channel,
                post: EditablePost::from_store(message),
            }),
            waits: false,
        }
    }

    pub(super) fn channel(&self) -> Option<NonZeroU64> {
        self.post.as_ref().map(|post| post.channel)
    }
}

fn link_button() -> Button {
    Button {
        id: format!("{LINK_MESSAGE}link"),
        label: "Link my account",
        danger: false,
        emoji: None,
        disabled: false,
    }
}

fn open_card() -> Card {
    let text = "## 🔗 Link your account\nPress **Link my account** to connect your Minecraft account to Discord.";
    Card::new(GREEN, None, vec![text.into()], vec![link_button()])
}

fn closed_card() -> Card {
    let text = "## 🔗 Link your account\nThis message is closed. Run /link instead.";
    Card::new(RED, None, vec![text.into()], vec![link_button()])
}

impl Core {
    // A message that went missing, such as after a failed post, comes back at start.
    pub(super) fn start_link_message(&mut self) -> Vec<Action> {
        match (self.settings.link_channel(), self.link_message.channel()) {
            (Some(channel), Some(posted)) if posted == channel => vec![],
            _ => self.link_message_moved(),
        }
    }

    // The link channel changed: the old message closes, and the new channel gets one.
    pub(super) fn link_message_moved(&mut self) -> Vec<Action> {
        let mut actions = self.forget_link_message(true);
        self.link_message.waits = !self.access().known();
        if self.link_message.waits {
            return actions;
        }
        if let Some(channel) = self.access().link_channel() {
            let card = open_card();
            let post = Post::Card { channel, card };
            let (tag, post) = self.posts.post(Owner::LinkMessage(channel), post);
            self.link_message.post = Some(LinkPost {
                channel,
                post: EditablePost::new(tag),
            });
            actions.push(post);
        }
        actions
    }

    // Only a bot that is still on the server of the message can close it. A message that is still
    // on its way closes once Discord names it.
    pub(super) fn forget_link_message(&mut self, close: bool) -> Vec<Action> {
        let Some(LinkPost { post, .. }) = self.link_message.post.take() else {
            return vec![];
        };
        let Some(closed) = post.end(closed_card(), &mut self.posts) else {
            return vec![];
        };
        let mut actions: Vec<Action> = close.then_some(closed).into_iter().collect();
        actions.push(Action::Save(Part::LinkMessage(None)));
        actions
    }

    pub(super) fn link_message_deleted(&mut self, messages: &[NonZeroU64]) -> Vec<Action> {
        let post = &mut self.link_message.post;
        if (post.take_if(|post| post.post.is_one_of(messages))).is_none() {
            return vec![];
        }
        let mut actions = vec![Action::Save(Part::LinkMessage(None))];
        actions.extend(self.link_message_moved());
        actions
    }

    // Another channel ends the post before Discord names it, so this post is the current one.
    pub(super) fn link_message_posted(
        &mut self,
        channel: NonZeroU64,
        outcome: PostOutcome,
    ) -> Vec<Action> {
        if let Some(message) = outcome.message() {
            if let Some(post) = &mut self.link_message.post {
                post.post.named(message);
            }
            return vec![Action::Save(Part::LinkMessage(Some(message)))];
        }
        self.link_message.post = None;
        if outcome == PostOutcome::WithoutId {
            let text = format!(
                "The link message in <#{channel}> is up, but Hybridge can't update it. You can delete it, because a new one comes at the next restart."
            );
            let card = alert(text, YELLOW);
            return vec![Action::alert(AlertKind::LinkMessageWithoutId, card)];
        }
        let text = format!(
            "Hybridge could not post the link message in <#{channel}>. Check that the bot can view and post in that channel."
        );
        let card = alert(text, RED);
        vec![Action::alert(AlertKind::LinkMessageNotPosted, card)]
    }

    // A press does not check the setting, so a message that the bot could not close still works.
    pub(super) fn link_message_pressed(
        &mut self,
        press: Press,
        action: &str,
        now: Instant,
    ) -> Vec<Action> {
        match action {
            "link" if self.settings.lookups() => vec![Action::Respond {
                interaction: press.interaction,
                response: Response::Modal {
                    id: format!("{LINK_MESSAGE}name"),
                    title: "Link your account".into(),
                    label: "Minecraft name".into(),
                    description: "Hybridge checks your Hypixel profile for your Discord name."
                        .into(),
                },
            }],
            "link" => self.start_link(press.user, Requester::press(press.interaction), now),
            "name" => {
                let requester = Requester::press(press.interaction);
                let name = press.values.concat().trim().to_string();
                self.start_profile_link(press.user, &press.username, name, requester, true, now)
            }
            _ => vec![],
        }
    }

    pub(super) fn link_message_access(&mut self) -> Vec<Action> {
        if !self.link_message.waits || !self.access().known() {
            return vec![];
        }
        self.link_message_moved()
    }
}
