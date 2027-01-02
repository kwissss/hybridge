// The question whether the bridge moved to another guild, which only an admin can answer.
use std::time::Instant;

use super::cards::{GREEN, RED};
use super::commands::{Level, failure_card};
use super::disabled::notice;
use super::discord_text::OutsideText;
use super::log_entry::LogEntry;
use super::member_list::ListWanted;
use super::panel_view::Style;
use super::{
    Action, AlertKind, Button, ButtonKind, Card, Core, KeptGuild, Mark, PanelButton, Press,
    Response,
};

const GUILD_CONFIRM: &str = "guild-confirm:";
const CONFIRM: &str = "Confirm guild";

// The guild that the button confirms, as `guild_alert` writes it.
pub(super) fn guild_button(id: &str) -> Option<&str> {
    id.strip_prefix(GUILD_CONFIRM)
}

pub(super) fn guild_alert(kept: &KeptGuild, new: &str) -> Action {
    let (old, name) = (OutsideText::from(&kept.name), OutsideText::from(new));
    let effect = format!(
        "The members of {old} keep their roles and records, and Hybridge changes nothing in the guild until an admin confirms it. Then everyone who isn't in {name} loses their guild roles and records."
    );
    let entry = LogEntry::new(Mark::Warning, "Bridge account in another guild", RED)
        .fact("Before", &old)
        .fact("After", &name)
        .fact("Effect", effect)
        .fact(
            "What to do",
            format!("If {name} is your guild now, press {CONFIRM}."),
        );
    let button = Button {
        id: format!("{GUILD_CONFIRM}{new}"),
        label: CONFIRM,
        kind: ButtonKind::Red,
        emoji: None,
        disabled: false,
    };
    let card = Card {
        buttons: vec![button],
        ..entry.into()
    };
    Action::alert(AlertKind::OtherGuild, card)
}

impl Core {
    pub(super) fn until_guild_shown(&self) -> String {
        match self.guild_asked_about() {
            Some(_) => "until an admin confirms the bridge account's new guild.".into(),
            None => "until Hybridge knows which guild the bridge account is in.".into(),
        }
    }

    pub(super) fn guild_problem(&self) -> Option<String> {
        if let Some(guild) = self.guild_unread() {
            let guild = OutsideText::from(guild);
            return Some(notice(
                &self.mark(Mark::Warning),
                "Hybridge can't read which guild the bridge account is in.",
                &format!("If it is {guild}, an admin can confirm it."),
            ));
        }
        let (old, new) = self.guild_asked_about()?;
        let (old, new) = (OutsideText::from(old), OutsideText::from(new));
        Some(notice(
            &self.mark(Mark::Warning),
            "The bridge account is in another guild:",
            &format!("{new}. An admin must confirm that it replaces {old}."),
        ))
    }

    // For the overview of an admin, because the alert comes once and needs a log channel. A guild
    // that Hypixel doesn't show has no alert.
    pub(super) fn guild_confirm_button(&self) -> Option<PanelButton> {
        let asked = self.guild_asked_about().map(|(_, new)| new);
        let guild = asked.or_else(|| self.guild_unread())?;
        Some(PanelButton {
            id: format!("{GUILD_CONFIRM}{guild}"),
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
        let (card, entry) = match refused {
            Some(_) => (
                failure_card(CONFIRM, &text),
                LogEntry::new(Mark::Error, "Guild not confirmed", RED),
            ),
            None => (
                Card::titled(CONFIRM, &text, GREEN),
                LogEntry::new(Mark::PageBridge, "Guild confirmed", GREEN),
            ),
        };
        let mut actions = vec![
            Action::Respond {
                interaction: press.interaction,
                response: Response::PrivateCard(card),
            },
            Action::audit(
                entry
                    .fact("Guild", name)
                    .fact("By", format!("<@{}>", press.user))
                    .fact_if("Reason", refused),
            ),
        ];
        if refused.is_none() {
            actions.extend(self.late_news_counted(now));
            actions.extend(self.save_kept_guild());
            self.want_member_list(ListWanted::Fresh, now);
        }
        actions
    }
}
