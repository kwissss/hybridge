use std::time::Instant;

use super::bans::Ban;
use super::cards::{RED, escaped, unix};
use super::commands::{Definition, ModerationCommand, bans, guild};
use super::last_seen::Presence;
use super::officer_actions::{Asker, Reply};
use super::panel_view::BLURPLE;
use super::{
    Action, Button, ButtonPress, Card, Core, FormField, Interaction, ModalSubmit, PanelResponse,
    PlayerUuid, Rank, Response,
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
        fields: &["Reason", "Duration, such as 30d. Empty for forever"],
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
    // A pending member, whom the directory could not name yet, has no UUID.
    pub(super) fn member_picked(
        &self,
        uuid: Option<PlayerUuid>,
        player: &str,
        interaction: Interaction,
    ) -> Vec<Action> {
        let facts = uuid.map(|uuid| self.member_facts(uuid));
        let rank = facts.as_ref().and_then(|facts| facts.rank);
        let rank = rank.map_or("not known yet", Rank::as_str);
        let seen = match facts.as_ref().map(|facts| &facts.presence) {
            Some(Presence::Online) => "🟢 Online now".to_string(),
            Some(Presence::Seen(at)) => format!("⚫ Seen <t:{}:R>", unix(*at)),
            Some(Presence::NotSeen) | None => "⚫ Not seen yet".into(),
        };
        let mut link = match facts.as_ref().and_then(|facts| facts.link) {
            Some(link) => format!("Linked to <@{}>", link.discord),
            None => "Not linked".into(),
        };
        if let Some(notice) = facts.as_ref().and_then(|facts| facts.away) {
            link.push_str(&format!("\nAway until <t:{}:f>", unix(notice.until)));
            if !notice.reason.is_empty() {
                link.push_str(&format!("\n-# {}", notice.reason));
            }
        }
        let ban = uuid.and_then(|uuid| self.bans.of(uuid));
        let ban_line = match (uuid, ban) {
            (None, _) => "Can't show bans yet, because Hybridge is still looking up this player. \
                          Pick them again in a minute."
                .into(),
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
        let card = Card::in_depth(
            if ban.is_some() { RED } else { BLURPLE },
            uuid,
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
        if action.fields.is_empty() {
            let command = ModerationCommand {
                definition: action.definition,
                arguments,
                asker: Asker::command(press.user, press.author.display_name, press.roles),
                reply: Reply::New(press.interaction),
            };
            return self.start_officer_action(command, now);
        }
        // A form that the first gate would refuse wastes the member's time.
        let name = press.author.display_name.clone();
        let asker = Asker::command(press.user, name, press.roles);
        let reply = Reply::New(press.interaction.clone());
        if let Err(refused) = self.pass_level(action.definition, asker, &arguments, reply, None) {
            return refused;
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
        let command = ModerationCommand {
            definition: action.definition,
            arguments,
            asker: Asker::command(submit.user, submit.author.display_name, submit.roles),
            reply: Reply::New(submit.interaction),
        };
        self.start_officer_action(command, now)
    }
}

fn card_action(id: &str) -> Option<(&'static CardAction, &str)> {
    let (name, player) = id.split_once(':')?;
    let action = ACTIONS
        .iter()
        .find(|action| action.definition.name == name)?;
    Some((action, player))
}
