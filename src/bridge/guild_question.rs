// The question whether the bridge moved to another guild, which only an admin can answer.
use std::time::Instant;

use super::cards::{GREEN, RED};
use super::commands::{Level, audit_entry, failure_card};
use super::disabled::notice;
use super::discord_text::OutsideText;
use super::member_list::ListWanted;
use super::panel_view::Style;
use super::{Action, AlertKind, Button, Card, Core, KeptGuild, Mark, PanelButton, Press, Response};

const GUILD_CONFIRM: &str = "guild-confirm:";
const CONFIRM: &str = "Confirm guild";

// The guild that the button confirms, as `guild_alert` writes it.
pub(super) fn guild_button(id: &str) -> Option<&str> {
    id.strip_prefix(GUILD_CONFIRM)
}

pub(super) fn guild_alert(kept: &KeptGuild, new: &str) -> Action {
    let (old, name) = (OutsideText::from(&kept.name), OutsideText::from(new));
    let text = format!(
        "The bridge account is in **{name}** now. The members of **{old}** keep their roles and records, and Hybridge changes nothing in the guild until an admin confirms it. Then everyone who isn't in **{name}** loses their guild roles and records."
    );
    let button = Button {
        id: format!("{GUILD_CONFIRM}{new}"),
        label: CONFIRM,
        danger: true,
        emoji: None,
        disabled: false,
    };
    let card = Card {
        buttons: vec![button],
        ..Card::titled("Another guild", &text, RED)
    };
    Action::alert(AlertKind::OtherGuild, card)
}

impl Core {
    // The line of the overview and the status card.
    pub(super) fn guild_problem(&self) -> Option<String> {
        let (old, new) = self.guild_asked_about()?;
        let (old, new) = (OutsideText::from(old), OutsideText::from(new));
        Some(notice(
            &self.mark(Mark::Warning),
            "The bridge account is in another guild:",
            &format!("{new}. An admin must confirm that it replaces {old}."),
        ))
    }

    // For the overview of an admin, because the alert comes once and needs a log channel.
    pub(super) fn guild_confirm_button(&self) -> Option<PanelButton> {
        let (_, new) = self.guild_asked_about()?;
        Some(PanelButton {
            id: format!("{GUILD_CONFIRM}{new}"),
            label: CONFIRM.into(),
            style: Style::Danger,
            disabled: false,
        })
    }

    pub(super) fn guild_confirm_pressed(
        &mut self,
        press: Press,
        guild: &str,
        now: Instant,
    ) -> Vec<Action> {
        let admin = self.panel_level(press.manager, press.user, &press.roles) == Level::Admin;
        let refused = match admin {
            false => Some("Only admins can confirm the guild."),
            true if !self.confirm_guild(guild) => Some("This question is out of date."),
            true => None,
        };
        let name = OutsideText::from(guild);
        let text = match refused {
            Some(text) => text.into(),
            None => format!("**{name}** is the guild now. Hybridge reads its member list."),
        };
        let (card, color) = match refused {
            Some(_) => (failure_card(CONFIRM, &text), RED),
            None => (Card::titled(CONFIRM, &text, GREEN), GREEN),
        };
        let mut actions = vec![
            Action::Respond {
                interaction: press.interaction,
                response: Response::PrivateCard(card),
            },
            Action::audit(audit_entry(
                CONFIRM,
                press.user,
                &name.to_string(),
                &text,
                color,
            )),
        ];
        if refused.is_none() {
            actions.extend(self.save_kept_guild());
            self.want_member_list(ListWanted::Fresh, now);
        }
        actions
    }
}
