use super::answer_style::and_list;
use super::commands::{Definition, Run, ban, demote, kick, mute, promote, set_rank, unmute};
use super::disabled::{WHO_GRANTS_IT, WHO_GRANTS_THEM};
use super::game_permissions::GamePermission;
use super::guild_ranks::GUILD_MASTER;
use super::member_card::ShownCard;
use super::{Core, PlayerUuid};

// A button of the member card, which runs the command of the same name.
pub(super) struct CardAction {
    pub(super) definition: &'static Definition,
    pub(super) label: &'static str,
    pub(super) emoji: &'static str,
    pub(super) danger: bool,
}

impl CardAction {
    // The bridge account's guild permission for the command in the game. None for a ban, which
    // only Hybridge keeps.
    fn permission(&self) -> Option<GamePermission> {
        match &self.definition.run {
            Run::Guild(guild) => guild.permission,
            _ => None,
        }
    }

    // A form asks for the arguments after the player, with these labels.
    pub(super) fn fields(&self) -> &'static [&'static str] {
        match &self.definition.run {
            Run::Guild(guild) => guild.second.labels(),
            // A ban, the one button that runs no guild command.
            _ => &["Reason", "Duration, such as 30d. Empty for forever"],
        }
    }
}

pub(super) const ACTIONS: [CardAction; 7] = [
    CardAction {
        definition: &promote::PROMOTE,
        label: "Promote",
        emoji: "⬆️",
        danger: false,
    },
    CardAction {
        definition: &demote::DEMOTE,
        label: "Demote",
        emoji: "⬇️",
        danger: false,
    },
    CardAction {
        definition: &set_rank::SETRANK,
        label: "Set rank",
        emoji: "🎖️",
        danger: false,
    },
    CardAction {
        definition: &mute::MUTE,
        label: "Mute",
        emoji: "🔇",
        danger: false,
    },
    CardAction {
        definition: &unmute::UNMUTE,
        label: "Unmute",
        emoji: "🔊",
        danger: false,
    },
    CardAction {
        definition: &kick::KICK,
        label: "Kick",
        emoji: "👢",
        danger: true,
    },
    CardAction {
        definition: &ban::BAN,
        label: "Ban",
        emoji: "🔨",
        danger: true,
    },
];

// Why a button of the card is grey, in the order that a button gives its reason.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Grey {
    Level,
    TurnedOff,
    BridgeAccount,
    Rank,
    Permission(GamePermission),
}

// The line under the buttons, with each reason once.
pub(super) fn footnote(greys: &[(&CardAction, Grey)]) -> Option<String> {
    let mut lines = Vec::new();
    let has = |reason| greys.iter().any(|&(_, grey)| grey == reason);
    if has(Grey::Level) {
        lines.push("You need an officer role for the grey buttons.".to_string());
    }
    if has(Grey::TurnedOff) {
        lines.push("Your roles can't use the grey buttons.".into());
    }
    if has(Grey::BridgeAccount) {
        let text = "This is the bridge account, so the grey buttons don't work on it.";
        lines.push(text.into());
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
        let hint = if permissions.len() == 1 {
            WHO_GRANTS_IT
        } else {
            WHO_GRANTS_THEM
        };
        lines.push(format!(
            "{} {verb} off until the bridge account's rank has {}. {hint}",
            and_list(&labels),
            and_list(&permissions)
        ));
    }
    (!lines.is_empty()).then(|| format!("-# {}", lines.join(" ")))
}

impl Core {
    // The card keeps to the admin users and the roles, so Manage Server, which opens the panel, counts for nothing.
    pub(super) fn grey(
        &self,
        action: &CardAction,
        &ShownCard {
            user, ref roles, ..
        }: &ShownCard,
        beyond_reach: Option<Grey>,
    ) -> Option<Grey> {
        if self.level_for(user, roles, action.definition) < action.definition.level {
            return Some(if self.level_of(user, roles) < action.definition.level {
                Grey::Level
            } else {
                Grey::TurnedOff
            });
        }
        if beyond_reach == Some(Grey::BridgeAccount) {
            return beyond_reach;
        }
        let permission = action.permission()?;
        if beyond_reach.is_some() {
            return beyond_reach;
        }
        (!self.may_in_game(permission)).then_some(Grey::Permission(permission))
    }

    // Hypixel acts on no member at or above the bridge account's rank, and on no Guild Master.
    // A member or a bridge account of an unknown rank is in reach until the gates find out.
    pub(super) fn beyond_reach(&self, uuid: PlayerUuid) -> Option<Grey> {
        if self.bridge_account.is(uuid) {
            return Some(Grey::BridgeAccount);
        }
        let place = self.member_place(uuid)?;
        let reach = self.rank_reach();
        let too_high = reach.account().is_some() && !reach.reaches(place)
            || self.listed_rank(uuid) == Some(&GUILD_MASTER.into());
        too_high.then_some(Grey::Rank)
    }
}
