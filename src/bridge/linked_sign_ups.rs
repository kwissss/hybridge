// A press on Join without a link gets a button to link. The link then finishes the sign-up, with
// all the checks of a press. Only a code skips the member list, because its player wrote in the
// guild's own chat.
use std::fmt::{self, Display};
use std::time::Instant;

use super::cards::{GREEN, YELLOW};
use super::head_emojis::HEAD_GAP;
use super::head_places::head_place;
use super::link_codes::UNDO;
use super::link_message::sign_up_link_button;
use super::marks::Mark;
use super::{Action, Caller, Card, CommandAnswer, Core, Link, PlayerUuid, Requester};

const COMPETITION: &str = "competition:";

// Where the member pressed Join. The ID of each button and form on the way to the link holds it, so
// it is not lost in a restart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum SignUpPlace {
    Waitlist,
    Competition(u64),
}

impl SignUpPlace {
    pub(super) fn parse(text: &str) -> Option<Self> {
        if text == "waitlist" {
            return Some(Self::Waitlist);
        }
        let id = text.strip_prefix(COMPETITION)?.parse().ok()?;
        Some(Self::Competition(id))
    }
}

impl Display for SignUpPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Waitlist => f.write_str("waitlist"),
            Self::Competition(id) => write!(f, "{COMPETITION}{id}"),
        }
    }
}

// What the press on Join says after the link, as Discord text.
pub(super) enum AfterLink {
    SignedUp(String),
    Refused(String),
}

// The link stays also after a refusal.
pub(super) fn linked_and(linked: &str, then: AfterLink) -> Card {
    let (then, color) = match then {
        AfterLink::SignedUp(text) => (text, GREEN),
        AfterLink::Refused(text) => (text, YELLOW),
    };
    Card::new(color, None, vec![format!("{linked} {then}")], Vec::new())
}

pub(super) fn link_first(place: SignUpPlace) -> Card {
    let text = "Link your Minecraft account first.";
    Card {
        undivided_buttons: true,
        ..Card::new(
            YELLOW,
            None,
            vec![text.into()],
            vec![sign_up_link_button(place)],
        )
    }
}

impl Core {
    pub(super) fn linked_sentence(&self, uuid: PlayerUuid, name: &impl Display) -> String {
        format!(
            "{}{HEAD_GAP}You are now linked to {}**{name}**.",
            self.mark(Mark::Success),
            head_place(Some(uuid))
        )
    }

    // After the link is made.
    pub(super) fn answer_link(
        &mut self,
        link: &Link,
        name: &impl Display,
        sign_up: Option<SignUpPlace>,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let linked = self.linked_sentence(link.uuid, name);
        let (then, saved) = match sign_up {
            None => {
                let card = Card::new(GREEN, None, vec![linked, UNDO.into()], Vec::new());
                return self.answer(requester, CommandAnswer::on_discord(card).private());
            }
            Some(SignUpPlace::Waitlist) => {
                return self.join_waitlist_after_link(link.discord, linked, requester, now);
            }
            Some(SignUpPlace::Competition(id)) => {
                self.join_competition_after_link(&Caller::Discord(link.discord), id, now)
            }
        };
        let mut actions = self.answer_linked_sign_up(&linked, then, requester);
        actions.extend(saved);
        actions
    }

    pub(super) fn answer_linked_sign_up(
        &mut self,
        linked: &str,
        then: AfterLink,
        requester: Requester,
    ) -> Vec<Action> {
        let mut card = linked_and(linked, then);
        card.sections.push(UNDO.into());
        self.answer(requester, CommandAnswer::on_discord(card).private())
    }
}
