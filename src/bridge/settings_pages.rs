use super::Mark;
use super::commands::Level;
use super::panel_pages::{Blocks, Page, Summary};
use super::setting::Key;

pub(super) const EDIT: &str = "Edit";

pub(super) static CHANNELS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Channels\nGuild {} · Officer {} · Log {}",
                core.shown(Key::GuildChannel),
                core.shown(Key::OfficerChannel),
                core.shown(Key::LogChannel),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "channels",
        Level::Admin,
        Mark::PageChannels,
        Blocks::Settings("## Channels"),
    )
};

pub(super) static LIMITS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Limits\nKicks {} · Mutes {} · Bans {}\nApproval for kicks {} · bans {} · demotions {}",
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
    ..Page::new(
        "limits",
        Level::Admin,
        Mark::PageLimits,
        Blocks::Settings("## Limits"),
    )
};

pub(super) static MESSAGES: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Messages\nLinks {} · Reactions {} · Filtered {}",
                core.shown(Key::LinkEncoder),
                core.shown(Key::Reactions),
                core.shown(Key::FilteredWords),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "messages",
        Level::Admin,
        Mark::PageMessages,
        Blocks::Settings("## Messages\nHow chat goes between the game and Discord."),
    )
};

pub(super) static COMMANDS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Commands\nPrefix {} · In the game {} · Fun {} · Auction prices {} · Networth {} · Coleweight {}",
                core.shown(Key::Prefix),
                core.shown(Key::GameCommands),
                core.shown(Key::FunCommands),
                core.shown(Key::AuctionPrices),
                core.shown(Key::Networth),
                core.shown(Key::Coleweight),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "commands",
        Level::Admin,
        Mark::PageCommands,
        Blocks::Settings(
            "## Commands\nThe commands that members can use in the game and on Discord.",
        ),
    )
};

pub(super) static CHIPS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Chips\nChips {} · An hour online {} · Daily {}",
                core.shown(Key::Chips),
                core.shown(Key::ChipsPerHour),
                core.shown(Key::DailyChips),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "chips",
        Level::Admin,
        Mark::PageChips,
        Blocks::Settings("## Chips\nPlay money that members earn online and bet for fun."),
    )
};

pub(super) static CHAT_LOOK: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Chat look\nLook {} · Hypixel rank {} · Guild rank {}",
                core.shown(Key::ChatLook),
                core.shown(Key::ChatHypixelRank),
                core.shown(Key::ChatGuildRank),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "chat_look",
        Level::Admin,
        Mark::PageChatLook,
        Blocks::Settings("## Chat look"),
    )
};

pub(super) static NOTIFICATIONS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            format!(
                "Guild notifications\nLogins {}",
                core.shown(Key::LoginNotices)
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "notifications",
        Level::Admin,
        Mark::PageNotifications,
        Blocks::Settings("## Guild notifications\nJoins, leaves, and rank changes from the game."),
    )
};

pub(super) static NEWS: Page = Page {
    summary: Some(Summary {
        text: |core, _| {
            let skyblock_events = [
                core.settings.new_mayor(),
                core.settings.election_opens(),
                core.settings.fishing_festival(),
                core.settings.spooky_festival(),
                core.settings.season_of_jerry(),
            ];
            format!(
                "Hypixel news\nHypixel status {} · SkyBlock updates {} · Patch notes {} · {} of {} SkyBlock events on",
                core.shown(Key::HypixelStatus),
                core.shown(Key::SkyBlockUpdates),
                core.shown(Key::PatchNotes),
                skyblock_events.iter().filter(|on| **on).count(),
                skyblock_events.len(),
            )
        },
        button: EDIT,
    }),
    ..Page::new(
        "news",
        Level::Admin,
        Mark::PageNews,
        Blocks::Settings("## Hypixel news\nIn guild chat and the guild channel."),
    )
};
