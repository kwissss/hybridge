use super::Core;
use super::commands::Level;
use super::member_list::ListWanted;
use super::panel_pages::{Blocks, Page, Summary};
use super::panel_view::Block;
use super::rank_picker::same_rank;
use super::setting::Key;

const EDIT: &str = "Edit";

pub(super) static CHANNELS: Page = Page {
    summary: Some(Summary {
        text: |core| {
            format!(
                "### 💬 Channels\nGuild {} · Officer {}\nLog {} · Notifications {}",
                core.shown(Key::GuildChannel),
                core.shown(Key::OfficerChannel),
                core.shown(Key::LogChannel),
                core.shown(Key::NotificationChannel),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "channels",
        Level::Admin,
        Blocks::Settings(
            "## 💬 Channels\nPick a channel, or clear the menu for none. Changes apply at once.",
        ),
    )
};

pub(super) static ROLES: Page = Page {
    summary: Some(Summary {
        text: roles_summary,
        button: EDIT,
    }),
    // The rank roles need the guild's ranks.
    opened: |core, _, _| {
        core.want_member_list(ListWanted::Any);
        Vec::new()
    },
    ..Page::new(
        "roles",
        Level::Admin,
        Blocks::Settings("## 🎭 Role sync\nRoles and nicknames follow the linked accounts."),
    )
};

pub(super) static RELAY: Page = Page {
    summary: Some(Summary {
        text: |core| {
            format!(
                "### 📨 Relay\nChat style {} · Prefix {} · Links {} · Filtered {}",
                core.shown(Key::ChatStyle),
                core.shown(Key::Prefix),
                core.shown(Key::LinkEncoder),
                core.shown(Key::FilteredWords),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "relay",
        Level::Admin,
        Blocks::Settings("## 📨 Relay\nHow messages cross between the game and Discord."),
    )
};

pub(super) static NOTIFICATIONS: Page = Page {
    summary: Some(Summary {
        text: |core| {
            format!(
                "### 📣 Guild notifications\nLogins {}\nHypixel status {} · SkyBlock updates {}",
                core.shown(Key::LoginNotices),
                core.shown(Key::HypixelStatus),
                core.shown(Key::SkyBlockUpdates),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "notifications",
        Level::Admin,
        Blocks::Settings(
            "## 📣 Guild notifications\nJoins, leaves, promotions, and other guild notifications on Discord.",
        ),
    )
};

pub(super) static HYPIXEL: Page = Page {
    summary: Some(Summary {
        text: |core| format!("### 🔑 Hypixel\nAPI key {}", core.key_status()),
        button: "Details",
    }),
    ..Page::new(
        "hypixel",
        Level::Admin,
        Blocks::Own(|core, _, _| {
            vec![Block::Text(format!(
                "## 🔑 Hypixel\nAPI key: **{}**\n-# The key stays on the host and never passes through Discord. To set or change it, set `HYBRIDGE__HYPIXEL__API_KEY` and restart Hybridge.",
                core.key_status()
            ))]
        }),
    )
};

fn roles_summary(core: &Core) -> String {
    let ranks = core.guild_ranks().names();
    let set = core.settings.rank_roles();
    let rank_count = if ranks.is_empty() {
        format!("{} set", set.len())
    } else {
        let count = ranks
            .iter()
            .filter(|rank| set.iter().any(|(name, _)| same_rank(name, rank)))
            .count();
        format!("{count} of {}", ranks.len())
    };
    format!(
        "### 🎭 Role sync\nVerified {} · Guild member {} · Join {} · Ranks {rank_count}\nNicknames {} · Auto-link {}",
        core.shown(Key::VerifiedRole),
        core.shown(Key::GuildMemberRoles),
        core.shown(Key::JoinRoles),
        core.shown(Key::SyncNicknames),
        core.shown(Key::AutoLink),
    )
}
