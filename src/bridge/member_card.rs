use std::num::NonZeroU64;
use std::time::Instant;

use super::bans::Ban;
use super::cards::{RED, escaped, unix};
use super::commands::{Definition, ModerationCommand, bans, guild};
use super::game_permissions::GamePermission;
use super::guild_ranks::GUILD_MASTER;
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
    emoji: &'static str,
    danger: bool,
    // The bridge account's guild permission for the command in the game. None for a ban, which
    // only Hybridge keeps.
    permission: Option<GamePermission>,
    // A form asks for the arguments after the player, with these labels.
    fields: &'static [&'static str],
}

const ACTIONS: [CardAction; 7] = [
    CardAction {
        definition: &guild::PROMOTE,
        label: "Promote",
        emoji: "⬆️",
        danger: false,
        permission: Some(GamePermission::ChangeRanks),
        fields: &[],
    },
    CardAction {
        definition: &guild::DEMOTE,
        label: "Demote",
        emoji: "⬇️",
        danger: false,
        permission: Some(GamePermission::ChangeRanks),
        fields: &[],
    },
    CardAction {
        definition: &guild::SETRANK,
        label: "Set rank",
        emoji: "🎖️",
        danger: false,
        permission: Some(GamePermission::ChangeRanks),
        fields: &["Rank"],
    },
    CardAction {
        definition: &guild::MUTE,
        label: "Mute",
        emoji: "🔇",
        danger: false,
        permission: Some(GamePermission::MuteMembers),
        fields: &["Duration, such as 30m or 2 weeks"],
    },
    CardAction {
        definition: &guild::UNMUTE,
        label: "Unmute",
        emoji: "🔊",
        danger: false,
        permission: Some(GamePermission::MuteMembers),
        fields: &[],
    },
    CardAction {
        definition: &guild::KICK,
        label: "Kick",
        emoji: "👢",
        danger: true,
        permission: Some(GamePermission::Kick),
        fields: &["Reason"],
    },
    CardAction {
        definition: &bans::BAN,
        label: "Ban",
        emoji: "🔨",
        danger: true,
        permission: None,
        fields: &["Reason", "Duration, such as 30d. Empty for forever"],
    },
];

// Why a button of the card is grey, in the order that a button gives its reason.
#[derive(Clone, Copy, PartialEq)]
enum Grey {
    Level,
    Rank,
    Permission(GamePermission),
}

// The line under the buttons, with each reason once.
fn footnote(greys: &[(&CardAction, Grey)]) -> Option<String> {
    let mut lines = Vec::new();
    let has = |reason| greys.iter().any(|&(_, grey)| grey == reason);
    if has(Grey::Level) {
        lines.push("You need an officer role for the grey buttons.".to_string());
    }
    if has(Grey::Rank) {
        lines.push("Their rank is too high for the bridge account.".into());
    }
    let mut labels = Vec::new();
    let mut permissions = Vec::new();
    for &(action, grey) in greys {
        if let Grey::Permission(permission) = grey {
            labels.push(action.label);
            if !permissions.contains(&permission.name()) {
                permissions.push(permission.name());
            }
        }
    }
    if !labels.is_empty() {
        let verb = if labels.len() == 1 { "is" } else { "are" };
        let plural = if permissions.len() == 1 { "" } else { "s" };
        lines.push(format!(
            "{} {verb} off until the bridge account's rank has the {} permission{plural}.",
            and_list(&labels),
            and_list(&permissions)
        ));
    }
    (!lines.is_empty()).then(|| format!("-# {}", lines.join(" ")))
}

fn and_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).into(),
        [first, second] => format!("{first} and {second}"),
        [others @ .., last] => format!("{}, and {last}", others.join(", ")),
    }
}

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
        roles: &[NonZeroU64],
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
        let beyond_reach = self.beyond_reach(uuid);
        let mut greys = Vec::new();
        let buttons = ACTIONS
            .iter()
            .map(|action| {
                let grey = self.grey(action, roles, beyond_reach);
                greys.extend(grey.map(|grey| (action, grey)));
                Button {
                    id: format!("{CARD}{}:{player}", action.definition.name),
                    label: action.label,
                    danger: action.danger,
                    emoji: Some(action.emoji),
                    disabled: grey.is_some(),
                }
            })
            .collect();
        let card = Card {
            footnote: footnote(&greys),
            ..Card::in_depth(
                if ban.is_some() { RED } else { BLURPLE },
                uuid,
                vec![
                    format!("## {}\nRank **{rank}**\n{seen}\n{link}", escaped(player)),
                    ban_line,
                ],
                buttons,
            )
        };
        vec![Action::Respond {
            interaction,
            response: Response::PrivateCard(card),
        }]
    }

    // The card keeps to the roles, so Manage Server, which opens the panel, counts for nothing.
    fn grey(&self, action: &CardAction, roles: &[NonZeroU64], beyond_reach: bool) -> Option<Grey> {
        if self.level_for(roles, action.definition) < action.definition.level {
            return Some(Grey::Level);
        }
        let permission = action.permission?;
        if beyond_reach {
            return Some(Grey::Rank);
        }
        (!self.may_in_game(permission)).then_some(Grey::Permission(permission))
    }

    // Hypixel acts on no member at or above the bridge account's rank, and on no Guild Master.
    // A member or a bridge account of an unknown rank is in reach until the gates find out.
    fn beyond_reach(&self, uuid: Option<PlayerUuid>) -> bool {
        let Some(uuid) = uuid else {
            return false;
        };
        let Some(place) = self.member_place(uuid) else {
            return false;
        };
        let reach = self.rank_reach();
        reach.account().is_some() && !reach.reaches(place)
            || self.listed_rank(uuid) == Some(&GUILD_MASTER.into())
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
