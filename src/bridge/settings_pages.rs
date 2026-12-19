use super::Core;
use super::commands::Level;
use super::components::Parts;
use super::member_list::ListWanted;
use super::panel_pages::{Area, Blocks, Control, Page, Summary};
use super::panel_view::{Block, Style, button};
use super::setting::Key;

const EDIT: &str = "Edit";

pub(super) static CHANNELS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### 💬 Channels\nGuild {} · Officer {} · Notifications {}",
                core.shown(Key::GuildChannel),
                core.shown(Key::OfficerChannel),
                match core.settings.notification_channel() {
                    Some(_) => core.shown(Key::NotificationChannel),
                    None => core.shown(Key::GuildChannel),
                },
            )
        },
        button: EDIT,
    }),
    ..Page::new("channels", Level::Admin, Blocks::Settings("## Channels"))
};

pub(super) static ROLES: Page = Page {
    summary: Some(Summary {
        text: |core, _| roles_summary(core),
        button: EDIT,
    }),
    ..Page::new(
        "roles",
        Level::Admin,
        Blocks::Own(|core, panel, _| {
            let mut parts = Parts::from(vec![
                Block::Text("## Role sync\nRoles follow linked accounts.".into()),
                Block::Divider { big: false },
            ]);
            parts.settings(core.setting_fields(panel, Area::Roles));
            parts.extend([
                Block::Section {
                    text: "**Rank roles**\nEach guild rank gets its own role.".into(),
                    button: button(
                        panel,
                        Control::Area(Area::RankRoles),
                        EDIT,
                        Style::Secondary,
                    ),
                },
                Block::Section {
                    text: "**Nicknames**\nNicknames become Minecraft names.".into(),
                    button: button(
                        panel,
                        Control::Area(Area::Nicknames),
                        EDIT,
                        Style::Secondary,
                    ),
                },
            ]);
            parts
        }),
    )
};

pub(super) static RANK_ROLES: Page = Page {
    // The rank roles need the guild's ranks.
    opened: |core, _, _| {
        core.want_member_list(ListWanted::Any);
        Vec::new()
    },
    ..Page::new(
        "rank_roles",
        Level::Admin,
        Blocks::Settings("## Rank roles\nLinked members in the guild get the role of their rank."),
    )
};

pub(super) static NICKNAMES: Page =
    Page::new("nicknames", Level::Admin, Blocks::Settings("## Nicknames"));

pub(super) static LIMITS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### Limits\nKicks {} · Mutes {} · Bans {}\nApproval for kicks {} · bans {} · demotions {}",
                core.shown(Key::KickLimit),
                core.shown(Key::MuteLimit),
                core.shown(Key::BanLimit),
                core.shown(Key::KickApproval),
                core.shown(Key::BanApproval),
                core.shown(Key::DemoteApproval),
            )
        },
        button: EDIT,
    }),
    ..Page::new("limits", Level::Admin, Blocks::Settings("## Limits"))
};

pub(super) static MESSAGES: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### 📨 Messages\nPrefix {} · Links {} · Filtered {}",
                core.shown(Key::Prefix),
                core.shown(Key::LinkEncoder),
                core.shown(Key::FilteredWords),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "messages",
        Level::Admin,
        Blocks::Settings("## Messages\nHow chat goes between the game and Discord."),
    )
};

pub(super) static CHAT_LOOK: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### 🎨 Chat look\nLook {} · Hypixel rank {} · Guild rank {}",
                core.shown(Key::ChatLook),
                core.shown(Key::ChatHypixelRank),
                core.shown(Key::ChatGuildRank),
            )
        },
        button: EDIT,
    }),
    ..Page::new("chat_look", Level::Admin, Blocks::Settings("## Chat look"))
};

pub(super) static NOTIFICATIONS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### 📣 Guild notifications\nLogins {}",
                core.shown(Key::LoginNotices)
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "notifications",
        Level::Admin,
        Blocks::Settings("## Guild notifications\nJoins, leaves, and rank changes from the game."),
    )
};

pub(super) static NEWS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### 📰 Hypixel news\nHypixel status {} · SkyBlock updates {}",
                core.shown(Key::HypixelStatus),
                core.shown(Key::SkyBlockUpdates),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "news",
        Level::Admin,
        Blocks::Settings("## Hypixel news\nIn guild chat and the guild channel."),
    )
};

pub(super) static HYPIXEL: Page = Page {
    summary: Some(Summary {
        text: |core, _| format!("### 🔑 Hypixel\nAPI key {}", core.key_status()),
        button: "Details",
    }),
    ..Page::new(
        "hypixel",
        Level::Admin,
        Blocks::Own(|core, _, _| {
            vec![Block::Text(format!(
                "## Hypixel\nAPI key: **{}**\n-# Set it with `HYBRIDGE__HYPIXEL__API_KEY` on the host, then restart. It never goes through Discord.",
                core.key_status()
            ))]
            .into()
        }),
    )
};

fn roles_summary(core: &Core) -> String {
    let ranks = core.guild_ranks().ranks();
    let set = core.settings.rank_roles();
    let rank_count = if ranks.is_empty() {
        format!("{} set", set.len())
    } else {
        let count = ranks
            .iter()
            .filter(|rank| set.iter().any(|(name, _)| name == *rank))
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
