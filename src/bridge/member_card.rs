use std::time::Instant;

use super::bans::Ban;
use super::commands::Invocation;
use super::commands::run::level_refusal;
use super::commands::{self, Definition, bans, guild};
use super::embeds::{RED, escaped, unix};
use super::last_seen::Presence;
use super::officer_actions::Reply;
use super::panel_view::BLURPLE;
use super::{
    Action, Button, ButtonPress, Card, Core, FormField, Interaction, ModalSubmit, PanelResponse,
    Response,
};

// The buttons of the member card and their forms, such as member:kick:Steve.
const CARD: &str = "member:";

// The command and the player of a button or a form of the member card.
pub(super) fn card_button(id: &str) -> Option<&str> {
    id.strip_prefix(CARD)
}

// A button of the member card, which runs the command of the same name.
struct CardAction {
    definition: &'static Definition,
    label: &'static str,
    danger: bool,
    // A form asks for the arguments after the player, with these labels.
    fields: &'static [&'static str],
}

const ACTIONS: [CardAction; 7] = [
    CardAction {
        definition: &guild::PROMOTE,
        label: "Promote",
        danger: false,
        fields: &[],
    },
    CardAction {
        definition: &guild::DEMOTE,
        label: "Demote",
        danger: false,
        fields: &[],
    },
    CardAction {
        definition: &guild::SETRANK,
        label: "Set rank",
        danger: false,
        fields: &["Rank"],
    },
    CardAction {
        definition: &guild::MUTE,
        label: "Mute",
        danger: false,
        fields: &["Duration, such as 30m or 2 weeks"],
    },
    CardAction {
        definition: &guild::UNMUTE,
        label: "Unmute",
        danger: false,
        fields: &[],
    },
    CardAction {
        definition: &guild::KICK,
        label: "Kick",
        danger: true,
        fields: &["Reason"],
    },
    CardAction {
        definition: &bans::BAN,
        label: "Ban",
        danger: true,
        fields: &["Reason", "Duration, such as 30d. Empty for no end"],
    },
];

fn ban_text(ban: &Ban) -> String {
    let ends = match ban.until {
        Some(until) => format!("ends <t:{}:R>", unix(until)),
        None => "no end".into(),
    };
    format!(
        "🚫 **Banned**, {ends}\n-# {} · by <@{}>",
        ban.reason, ban.officer
    )
}

impl Core {
    // The card is private, so an action never changes the shared panel for others.
    pub(super) fn member_picked(&self, player: &str, interaction: Interaction) -> Vec<Action> {
        let rank = self
            .roster_members()
            .find(|(name, _)| name.eq_ignore_ascii_case(player))
            .and_then(|(_, rank)| rank.as_deref())
            .unwrap_or("not known yet");
        let seen = match self.presence(player) {
            Presence::Online => "🟢 Online now".to_string(),
            Presence::Seen(at) => format!("⚫ Seen <t:{}:R>", unix(at)),
            Presence::NotSeen => "⚫ Not seen yet".into(),
        };
        let linked = self.link_of_player(player);
        let mut link = match linked {
            Some(link) => format!("Linked to <@{}>", link.discord),
            None => "No linked Discord user".into(),
        };
        if let Some(notice) = linked.and_then(|link| self.inactivity_notice(link.discord)) {
            link.push_str(&format!("\nAway until <t:{}:f>", unix(notice.until)));
            if !notice.reason.is_empty() {
                link.push_str(&format!("\n-# {}", notice.reason));
            }
        }
        let uuid = self.uuid_of(player);
        let ban = uuid.and_then(|uuid| self.bans.of(uuid));
        let ban_line = match (uuid, ban) {
            (None, _) => {
                "Hybridge cannot check the bans yet, because the player directory does not know this player's UUID.".into()
            }
            (Some(_), Some(ban)) => ban_text(ban),
            (Some(_), None) => "Not banned".into(),
        };
        let buttons = ACTIONS
            .iter()
            .map(|action| Button {
                id: format!("{CARD}{}:{player}", action.definition.name),
                label: action.label,
                danger: action.danger,
            })
            .collect();
        let card = Card::new(
            if ban.is_some() { RED } else { BLURPLE },
            Some(player),
            vec![
                format!("## {}\nRank **{rank}**\n{seen}\n{link}", escaped(player)),
                ban_line,
            ],
            buttons,
        );
        vec![Action::Respond {
            interaction,
            response: Response::PrivateCard(card),
        }]
    }

    // The button's ID names the command and the player, such as member:kick:Steve.
    pub(super) fn member_button_pressed(
        &mut self,
        press: ButtonPress,
        id: &str,
        now: Instant,
    ) -> Vec<Action> {
        let Some((action, player)) = card_action(id) else {
            return vec![];
        };
        let arguments = vec![player.to_string()];
        let level = self.level_for(&press.roles, action.definition);
        if level < action.definition.level {
            let command = commands::written(action.definition, &arguments);
            let reply = Reply::New(press.interaction);
            return level_refusal(action.definition, press.user, &command, reply);
        }
        if action.fields.is_empty() {
            let invocation = Invocation::on_discord(
                arguments,
                press.user,
                &press.author,
                &press.roles,
                level,
                press.interaction,
            );
            return self.run_privately(action.definition, invocation, now);
        }
        let fields = action
            .fields
            .iter()
            .zip(&action.definition.arguments[1..])
            .map(|(label, argument)| FormField {
                label: (*label).into(),
                value: String::new(),
                long: false,
                max_length: argument.max_length,
                required: argument.required,
            })
            .collect();
        vec![Action::PanelRespond {
            interaction: press.interaction,
            response: PanelResponse::Form {
                id: format!("{CARD}{id}"),
                title: format!("{}: {player}", action.label),
                fields,
            },
        }]
    }

    pub(super) fn member_form_submitted(
        &mut self,
        submit: ModalSubmit,
        id: &str,
        now: Instant,
    ) -> Vec<Action> {
        let Some((action, player)) = card_action(id) else {
            return vec![];
        };
        let mut arguments = vec![player.to_string()];
        arguments.extend(submit.values);
        // The gates of the command check the level.
        let level = self.level_for(&submit.roles, action.definition);
        let invocation = Invocation::on_discord(
            arguments,
            submit.user,
            &submit.author,
            &submit.roles,
            level,
            submit.interaction,
        );
        self.run_privately(action.definition, invocation, now)
    }
}

fn card_action(id: &str) -> Option<(&'static CardAction, &str)> {
    let (name, player) = id.split_once(':')?;
    let action = ACTIONS
        .iter()
        .find(|action| action.definition.name == name)?;
    Some((action, player))
}
