use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{GREEN, RED};
use super::commands::Invocation;
use super::commands::next_rank::NEXT_RANK;
use super::disabled::Feature;
use super::posts::Owner;
use super::profile_links::Fallback;
use super::requester::Caller;
use super::setting::Settings;
use super::standing_post::{StandingFeature, StandingPost};
use super::{
    Action, AlertKind, Button, Card, Core, Mark, MentionNames, MessageRef, Part, Press, Requester,
    Response,
};

const LINK_MESSAGE: &str = "link-message:";

// What a button of the link message does, or the form that one opens.
pub(super) fn link_message_button(id: &str) -> Option<&str> {
    id.strip_prefix(LINK_MESSAGE)
}

pub(super) struct LinkMessage {
    post: StandingPost,
    // Whether the post shows the rank button. The store does not tell it for its post, which gets
    // an edit after the start anyway.
    rank_button: bool,
}

impl LinkMessage {
    pub(super) fn new(stored: Option<MessageRef>) -> Self {
        Self {
            post: StandingPost::new(stored),
            rank_button: false,
        }
    }
}

impl StandingFeature for LinkMessage {
    const ICON: Mark = Mark::Link;
    const NOT_POSTED: (AlertKind, &'static str) =
        (AlertKind::LinkMessageNotPosted, "Link message not posted");
    const WITHOUT_ID: (AlertKind, &'static str) = (
        AlertKind::LinkMessageWithoutId,
        "Link message can't be updated",
    );

    fn standing(core: &mut Core) -> &mut StandingPost {
        &mut core.link_message.post
    }

    fn channel(settings: &Settings) -> Option<NonZeroU64> {
        settings.link_channel()
    }

    fn owner(_: &Core, channel: NonZeroU64) -> Owner {
        Owner::LinkMessage(channel)
    }

    fn card(core: &mut Core) -> Card {
        let rank_button = core.shows_rank_button();
        core.link_message.rank_button = rank_button;
        open_card(rank_button)
    }

    fn closed_card() -> Card {
        let text = "## 🔗 Link your account\nThis message is closed. Run /link instead.";
        Card::new(RED, None, vec![text.into()], vec![link_button()])
    }

    fn save(core: &mut Core, _: Instant) -> Vec<Action> {
        vec![Action::Save(Part::LinkMessage(
            core.link_message.post.message(),
        ))]
    }
}

fn button(action: &str, label: &'static str) -> Button {
    Button {
        id: format!("{LINK_MESSAGE}{action}"),
        label,
        danger: false,
        emoji: None,
        disabled: false,
    }
}

fn link_button() -> Button {
    button("link", "Link my account")
}

fn open_card(rank_button: bool) -> Card {
    let mut text = "## 🔗 Link your account\nPress **Link my account** to connect your Minecraft account to Discord.".to_string();
    let mut buttons = vec![link_button()];
    if rank_button {
        text.push_str(" Press **Check my rank** to see what you need for the next guild rank, and to get it when you have it.");
        buttons.push(button("rank", "Check my rank"));
    }
    Card::new(GREEN, None, vec![text], buttons)
}

impl Core {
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
            "link" => self.start_link(
                press.user,
                &press.username,
                Requester::press(press.interaction),
                now,
            ),
            "name" => {
                let requester = Requester::press(press.interaction);
                let name = press.values.concat().trim().to_string();
                let fallback = Fallback::ReasonAndCode;
                self.start_profile_link(press.user, &press.username, name, requester, fallback, now)
            }
            "rank" => self.rank_pressed(press, now),
            _ => vec![],
        }
    }

    fn rank_pressed(&mut self, press: Press, now: Instant) -> Vec<Action> {
        if self.links.of_discord(press.user).is_none() {
            return vec![Action::Respond {
                interaction: press.interaction,
                response: Response::PrivateCard(self.link_hint(press.user)),
            }];
        }
        let invocation = Invocation {
            definition: &NEXT_RANK,
            arguments: Vec::new(),
            caller: Caller::Discord(press.user),
            requester: Requester::private_press(press.interaction),
            level: self.level_of(press.user, &press.roles),
            username: press.username,
            display_name: press.name,
            names: MentionNames::default(),
            profile: None,
            mentioned: None,
        };
        self.run_command(invocation, now)
    }

    fn shows_rank_button(&self) -> bool {
        self.settings.auto_ranks() && self.can_run(Feature::AutoRanks)
    }

    pub(super) fn link_message_tick(&mut self) -> Option<Action> {
        let changed = self.link_message.rank_button != self.shows_rank_button();
        self.edit_standing::<LinkMessage>(changed)
    }
}
