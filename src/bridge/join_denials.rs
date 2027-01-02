use std::time::Instant;

use super::audit_entries::refused;
use super::cards::{GREEN, RED};
use super::commands::accept::ACCEPT;
use super::commands::failure_card;
use super::discord_text::OutsideText;
use super::join_card_facts::Denial;
use super::join_cards::{DENY, Pressed, Stage, denied_heading, joined_heading, skycrypt_button};
use super::log_entry::LogEntry;
use super::member_list::Membership;
use super::{Action, Card, Core, Mark, PlayerUuid, Press, Response};

const TITLE: &str = "Deny";

// The player of the request that the Deny button denies.
pub(super) fn deny_button(id: &str) -> Option<&str> {
    id.strip_prefix(DENY)
}

fn respond(press: &Press, response: Response) -> Action {
    Action::Respond {
        interaction: press.interaction.clone(),
        response,
    }
}

fn already_denied(press: &Press, title: &str, denial: Denial) -> Vec<Action> {
    let text = format!("<@{}> already denied this request.", denial.by);
    vec![respond(
        press,
        Response::PrivateCard(failure_card(title, &text)),
    )]
}

fn denied_entry(player: &str, uuid: Option<PlayerUuid>, denial: Denial) -> Action {
    let entry = LogEntry::new(Mark::Error, "Join request denied", RED)
        .about(uuid)
        .fact("Player", OutsideText::from(player))
        .fact("By", format!("<@{}>", denial.by));
    Action::audit(entry)
}

// A denial stays in the bridge, because no command of Hypixel for it is known. The request runs
// out in the game.
impl Core {
    pub(super) fn deny_pressed(&mut self, press: Press, player: &str, now: Instant) -> Vec<Action> {
        if self.level_for(press.user, &press.roles, &ACCEPT) < ACCEPT.level {
            let text = "Only officers can deny join requests.";
            let pressed = format!("Deny on {}'s request", OutsideText::from(player));
            let entry = refused(&pressed, &format!("<@{}>", press.user), text);
            return vec![
                respond(&press, Response::PrivateCard(failure_card(TITLE, text))),
                Action::audit(entry),
            ];
        }
        let denial = Denial {
            by: press.user,
            at: self.wall_time(now),
        };
        let card = match self.join_cards.pressed(press.message, player) {
            Pressed::Posted(card) => card,
            Pressed::Ended => return already_ended(&press),
            Pressed::Denied(denial) => return already_denied(&press, TITLE, denial),
            Pressed::Unknown => return self.deny_unknown_card(&press, player, denial),
        };
        match card.stage {
            Stage::Denied(denial) => return already_denied(&press, TITLE, denial),
            Stage::Open if now < card.until => {}
            Stage::Open | Stage::Expired => return already_ended(&press),
        }
        let (tag, uuid, name) = (card.post.tag(), card.uuid, card.player.name.clone());
        let mut actions = vec![respond(&press, Response::Unchanged)];
        actions.extend(self.edit_join_cards(|_, card| {
            let same_player = uuid.is_some() && card.uuid == uuid;
            let denies = (card.post.tag() == tag || same_player)
                && matches!(card.stage, Stage::Open)
                && now < card.until;
            if denies {
                card.stage = Stage::Denied(denial);
            }
            denies
        }));
        actions.push(denied_entry(&name, uuid, denial));
        actions
    }

    // The button has only the name, so the card loses its facts and the Hypixel rank.
    fn deny_unknown_card(&mut self, press: &Press, player: &str, denial: Denial) -> Vec<Action> {
        let uuid = self.uuid_of(player);
        let joined = uuid.is_some_and(|uuid| self.membership(uuid) == Membership::In);
        let shown = OutsideText::from(player);
        let (color, text) = if joined {
            (GREEN, joined_heading(shown))
        } else {
            let text = format!("{}\n{}", denied_heading(shown), denial.small_line());
            (RED, text)
        };
        let card = Card::in_depth(color, uuid, vec![text], vec![skycrypt_button(player)]);
        if let Some(message) = press.message {
            if joined {
                self.join_cards.remember_ended(message);
            } else {
                self.join_cards.remember_denied(message, denial);
            }
        }
        let entry = (!joined).then(|| denied_entry(player, uuid, denial));
        [respond(press, Response::UpdateCard(card))]
            .into_iter()
            .chain(entry)
            .collect()
    }

    // A screen can still show the Accept button of a card that an officer denied. Without the
    // right to accept, the press gets the same refusal as on any other card.
    pub(super) fn accept_on_denied(&self, press: &Press, player: &str) -> Option<Vec<Action>> {
        if self.level_for(press.user, &press.roles, &ACCEPT) < ACCEPT.level {
            return None;
        }
        match self.join_cards.pressed(press.message, player) {
            Pressed::Posted(card) => match card.stage {
                Stage::Denied(denial) => Some(already_denied(press, ACCEPT.title, denial)),
                Stage::Open | Stage::Expired => None,
            },
            Pressed::Denied(denial) => Some(already_denied(press, ACCEPT.title, denial)),
            Pressed::Ended | Pressed::Unknown => None,
        }
    }
}

fn already_ended(press: &Press) -> Vec<Action> {
    let text = "This request already ended.";
    vec![respond(
        press,
        Response::PrivateCard(failure_card(TITLE, text)),
    )]
}
