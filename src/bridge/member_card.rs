use super::bans::Ban;
use super::commands::{Definition, bans, guild};
use super::embeds::{RED, escaped, unix};
use super::panel_view::BLURPLE;
use super::{Action, Button, Card, Core, Interaction, Response};

// A button of the member card, which runs the command of the same name.
struct CardAction {
    definition: &'static Definition,
    label: &'static str,
    danger: bool,
}

const ACTIONS: [CardAction; 7] = [
    CardAction {
        definition: &guild::PROMOTE,
        label: "Promote",
        danger: false,
    },
    CardAction {
        definition: &guild::DEMOTE,
        label: "Demote",
        danger: false,
    },
    CardAction {
        definition: &guild::SETRANK,
        label: "Set rank",
        danger: false,
    },
    CardAction {
        definition: &guild::MUTE,
        label: "Mute",
        danger: false,
    },
    CardAction {
        definition: &guild::UNMUTE,
        label: "Unmute",
        danger: false,
    },
    CardAction {
        definition: &guild::KICK,
        label: "Kick",
        danger: true,
    },
    CardAction {
        definition: &bans::BAN,
        label: "Ban",
        danger: true,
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
        let seen = if self.last_seen.online(player) {
            "🟢 Online now".to_string()
        } else {
            match self.last_seen.of_player(player) {
                Some(at) => format!("⚫ Seen <t:{}:R>", unix(at)),
                None => "⚫ Not seen yet".into(),
            }
        };
        let link = match self.links.of_player(player) {
            Some(link) => format!("Linked to <@{}>", link.discord),
            None => "No linked Discord user".into(),
        };
        // A ban follows the UUID, and a member without a last seen row has none known.
        let ban = self
            .last_seen
            .uuid_of(player)
            .and_then(|uuid| self.bans.of(uuid))
            .or_else(|| {
                self.bans
                    .all()
                    .iter()
                    .find(|ban| ban.player.eq_ignore_ascii_case(player))
            });
        let buttons = ACTIONS
            .iter()
            .map(|action| Button {
                id: format!("member:{}:{player}", action.definition.name),
                label: action.label,
                danger: action.danger,
            })
            .collect();
        let card = Card::new(
            if ban.is_some() { RED } else { BLURPLE },
            Some(player),
            vec![
                format!("## {}\nRank **{rank}**\n{seen}\n{link}", escaped(player)),
                ban.map_or_else(|| "Not banned".into(), ban_text),
            ],
            buttons,
        );
        vec![Action::Respond {
            interaction,
            response: Response::PrivateCard(card),
        }]
    }
}
