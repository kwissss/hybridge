// The direct message after an inactivity notice ran out, whose button opens a form for a new one.
use std::num::NonZeroU64;
use std::time::Instant;

use super::cards::YELLOW;
use super::commands::inactivity::{INACTIVITY, answer};
use super::head_places::head_place;
use super::inactivity::LINK_FIRST;
use super::{
    Action, Button, ButtonKind, Caller, Core, FormField, PanelResponse, Press, Requester, Response,
};

// Discord keeps the button over a restart, so its ID never changes.
const BUTTON: &str = "still-away:open";
const FORM: &str = "still-away:set";

#[derive(Clone, Copy)]
pub(super) enum StillAway {
    Open,
    Set,
}

pub(super) fn still_away_control(id: &str) -> Option<StillAway> {
    match id {
        BUTTON => Some(StillAway::Open),
        FORM => Some(StillAway::Set),
        _ => None,
    }
}

impl Core {
    pub(super) fn inactivity_ended_dm(&self, member: NonZeroU64) -> Action {
        // A notice that ran out while the bridge was off ends before Hypixel shows the guild.
        let guild = match self.shown_guild.name() {
            Some(_) => self.guild_in_dm(),
            None => self.kept_guild_in_dm(),
        };
        let mut sections = vec![format!(
            "### Your inactivity notice in {guild} ended\n\
             If you're still away, press the button to set a new one."
        )];
        if let Some(link) = self.links.of_discord(member) {
            let (head, name) = (head_place(Some(link.uuid)), self.link_name(link));
            sections.push(format!("-# Linked account · {head}{name}"));
        }
        let button = Button {
            id: BUTTON.into(),
            label: "I'm still away",
            kind: ButtonKind::Grey,
            emoji: None,
            disabled: false,
        };
        Action::DirectMessage {
            member,
            card: self.direct_message(YELLOW, sections, vec![button]),
        }
    }

    // The message can name an account that the member had before, so only the link of now counts.
    pub(super) fn still_away_pressed(
        &mut self,
        press: Press,
        control: StillAway,
        now: Instant,
    ) -> Vec<Action> {
        let Some(link) = self.links.of_discord(press.user).cloned() else {
            return vec![Action::Respond {
                interaction: press.interaction,
                response: Response::PrivateCard(self.refusal(LINK_FIRST)),
            }];
        };
        match control {
            StillAway::Open => vec![Action::PanelRespond {
                interaction: press.interaction,
                response: form(),
            }],
            StillAway::Set => {
                let caller = Caller::Discord(press.user);
                let requester = Requester::press(press.interaction);
                if let Some(wait) = self.start_use(&INACTIVITY, &caller, &requester, now) {
                    return wait;
                }
                let typed = |index: usize| press.values.get(index).map_or("", |text| text.trim());
                let changed = self.set_inactivity(Some(link), None, typed(0), typed(1), now);
                if changed.is_err() {
                    // The member can correct the form at once.
                    self.end_cooldown(&caller, INACTIVITY.name);
                }
                answer(self, requester, changed)
            }
        }
    }
}

// The duration and the reason, with the limits of /inactivity. `Response::Modal` has room for one
// field only.
fn form() -> PanelResponse {
    let fields = INACTIVITY.arguments.iter().take(2);
    PanelResponse::Form {
        id: FORM.into(),
        title: INACTIVITY.title.into(),
        fields: fields
            .map(|argument| FormField {
                label: argument.description.into(),
                value: String::new(),
                long: false,
                max_length: argument.max_length,
                required: argument.required,
            })
            .collect(),
    }
}
