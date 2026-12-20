use super::Mark;
use super::commands::Level;
use super::panel_pages::{Blocks, Page, Summary};
use super::setting::Key;

pub(super) const EDIT: &str = "Edit";

pub(super) static CHANNELS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### {} Channels\nGuild {} · Officer {} · Log {} · Notifications {}",
                core.mark(Mark::PageChannels),
                core.shown(Key::GuildChannel),
                core.shown(Key::OfficerChannel),
                core.shown(Key::LogChannel),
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

pub(super) static LIMITS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "### {} Limits\nKicks {} · Mutes {} · Bans {}\nApproval for kicks {} · bans {} · demotions {}",
                core.mark(Mark::PageLimits),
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
                "### {} Messages\nPrefix {} · Links {} · Filtered {}",
                core.mark(Mark::PageMessages),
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
                "### {} Chat look\nLook {} · Hypixel rank {} · Guild rank {}",
                core.mark(Mark::PageChatLook),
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
                "### {} Guild notifications\nLogins {}",
                core.mark(Mark::PageNotifications),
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
                "### {} Hypixel news\nHypixel status {} · SkyBlock updates {}",
                core.mark(Mark::PageNews),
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
