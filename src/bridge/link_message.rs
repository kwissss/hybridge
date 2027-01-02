use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::{GREEN, RED, YELLOW};
use super::coleweight::top;
use super::commands::Invocation;
use super::commands::next_rank::NEXT_RANK;
use super::commands::requirements::REQUIREMENTS;
use super::disabled::Feature;
use super::guild_minimums::Check;
use super::linked_sign_ups::SignUpPlace;
use super::member_list::Membership;
use super::posts::Owner;
use super::profile_links::Fallback;
use super::requester::Caller;
use super::setting::Settings;
use super::standing_post::{StandingFeature, StandingPost};
use super::{
    Action, AlertKind, Button, ButtonKind, Card, Core, Mark, MentionNames, MessageRef, Part,
    PlayerUuid, Press, Requester, Response,
};

const LINK_MESSAGE: &str = "link-message:";

// What a button of the link message does, or the form that one opens.
pub(super) fn link_message_button(id: &str) -> Option<&str> {
    id.strip_prefix(LINK_MESSAGE)
}

#[derive(Clone, Copy, PartialEq)]
enum Progress {
    // The guild asks for nothing, and automatic ranks can't run.
    Hidden,
    Requirements,
    NextRank,
}

pub(super) struct LinkMessage {
    post: StandingPost,
    // What the post says about the progress button. The store does not tell it for its post, which
    // gets an edit after the start anyway.
    progress: Progress,
}

impl LinkMessage {
    pub(super) fn new(stored: Option<MessageRef>) -> Self {
        Self {
            post: StandingPost::new(stored),
            progress: Progress::Hidden,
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
        let progress = core.shown_progress();
        core.link_message.progress = progress;
        open_card(progress)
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
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    }
}

pub(super) fn link_button() -> Button {
    button("link", "Link my account")
}

// After the link, the member signs up at this place.
pub(super) fn sign_up_link_button(place: SignUpPlace) -> Button {
    button(&format!("link:{place}"), "Link my account")
}

// It answers in every message that holds it, also in a direct message.
pub(super) fn progress_button() -> Button {
    button("rank", "Check my progress")
}

fn open_card(progress: Progress) -> Card {
    let mut text =
        "Press **Link my account** to link your Minecraft account to Discord.".to_string();
    let mut buttons = vec![link_button()];
    if progress != Progress::Hidden {
        text.push_str("\n\nPress **Check my progress** to see what the guild asks for.");
        buttons.push(progress_button());
    }
    if progress == Progress::NextRank {
        text.push_str(" If you're in the guild, you see what you need for the next rank. If you already have everything for that rank, you get it right away.");
    }
    let sections = vec!["## 🔗 Link your account".into(), text];
    Card::new(GREEN, None, sections, buttons)
}

impl Core {
    // A press does not check the setting, so a message that the bot could not close still works.
    pub(super) fn link_message_pressed(
        &mut self,
        press: Press,
        action: &str,
        now: Instant,
    ) -> Vec<Action> {
        let (action, sign_up) = match action.split_once(':') {
            Some((action, place)) => (action, SignUpPlace::parse(place)),
            None => (action, None),
        };
        match action {
            "link" if self.settings.lookups() => vec![Action::Respond {
                interaction: press.interaction,
                response: Response::Modal {
                    id: match sign_up {
                        Some(place) => format!("{LINK_MESSAGE}name:{place}"),
                        None => format!("{LINK_MESSAGE}name"),
                    },
                    title: "Link your account".into(),
                    label: "Minecraft name".into(),
                    description: "Hybridge checks your Hypixel profile for your Discord name."
                        .into(),
                },
            }],
            "link" => self.start_link(
                press.user,
                &press.username,
                sign_up,
                Requester::press(press.interaction),
                now,
            ),
            "name" => {
                let requester = Requester::press(press.interaction);
                let name = press.values.concat().trim().to_string();
                let fallback = Fallback::ReasonAndCode(sign_up);
                self.start_profile_link(press.user, &press.username, name, requester, fallback, now)
            }
            "rank" => self.progress_pressed(press, now),
            _ => vec![],
        }
    }

    fn progress_pressed(&mut self, press: Press, now: Instant) -> Vec<Action> {
        let Some(link) = self.links.of_discord(press.user) else {
            return vec![Action::Respond {
                interaction: press.interaction,
                response: Response::PrivateCard(self.progress_without_link()),
            }];
        };
        let definition = if self.next_rank_helps(link.uuid) {
            &NEXT_RANK
        } else {
            &REQUIREMENTS
        };
        let invocation = Invocation {
            definition,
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

    // Outside a guild, the member list never comes, or is the one of the guild that the account left.
    fn next_rank_helps(&self, player: PlayerUuid) -> bool {
        self.shows_next_rank()
            && !self.bridge_account.outside_guild()
            && match self.membership(player) {
                Membership::In => true,
                // After the first list, a name whose lookup failed can stay unknown for hours.
                Membership::Unknown => !self.member_list_known(),
                // Most players who may have been renamed are outside the guild.
                Membership::Outside | Membership::MaybeRenamed => false,
            }
    }

    fn progress_without_link(&self) -> Card {
        let level = self.settings.min_level();
        let level = (level > 0).then(|| format!("SkyBlock level {level}"));
        let place = (self.settings.max_coleweight_place())
            .map(|lowest| format!("a place in {} in Coleweight", top(lowest)));
        let asked: Vec<String> = level.into_iter().chain(place).collect();
        let text = if asked.is_empty() {
            "Link your Minecraft account first.".into()
        } else {
            format!(
                "The guild asks for {}. Link your Minecraft account to see how you compare.",
                asked.join(" and ")
            )
        };
        Card {
            undivided_buttons: true,
            ..Card::new(YELLOW, None, vec![text], vec![link_button()])
        }
    }

    fn shows_next_rank(&self) -> bool {
        self.settings.auto_ranks() && self.can_run(Feature::AutoRanks)
    }

    fn shown_progress(&self) -> Progress {
        let has_requirement = self.settings.level_check() != Check::NotNeeded
            || self.settings.place_check() != Check::NotNeeded;
        if self.shows_next_rank() {
            Progress::NextRank
        } else if has_requirement {
            Progress::Requirements
        } else {
            Progress::Hidden
        }
    }

    pub(super) fn link_message_tick(&mut self) -> Option<Action> {
        let changed = self.link_message.progress != self.shown_progress();
        self.edit_standing::<LinkMessage>(changed)
    }
}
