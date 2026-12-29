use std::time::Duration;

use super::{PlayerUuid, ProfileId};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Fetch {
    // A player name in lowercase, for the Mojang API.
    UuidOfName(String),
    // 2 to 10 player names in lowercase, for the Mojang API, which leaves out a name that no
    // player has. Only lookups in the background go out together.
    UuidsOfNames(Vec<String>),
    // A player UUID, for the player's name from the Mojang API.
    NameOfUuid(PlayerUuid),
    // A player UUID, for the Hypixel API.
    Profiles(PlayerUuid),
    // A player UUID, for the Discord name and the last logout on the player's Hypixel profile.
    Player(PlayerUuid),
    // A player UUID, for whether the player is online on Hypixel, and in which game.
    OnlineStatus(PlayerUuid),
    // The museum of a SkyBlock profile, with what each of its members donated.
    Museum(ProfileId),
    // A small request that only shows whether Hypixel accepts the application key.
    KeyCheck,
    // The same for the Guild key.
    GuildKeyCheck,
    // The bridge account's UUID, for its guild.
    Guild(PlayerUuid),
    // A player UUID, for the guild that the player is in, which can be any guild.
    GuildOf(PlayerUuid),
    // The incidents on Hypixel's status page.
    HypixelStatus,
    // The scheduled maintenance on Hypixel's status page, which its incidents leave out.
    HypixelMaintenance,
    // The SkyBlock skills resource, for the SkyBlock version in it.
    SkyBlockVersion,
    // The mayor of SkyBlock, and the election while voting is open.
    Election,
    // A command that soopy.dev answers, with its arguments, and the name of the player who asks.
    Soopy { user: String, command: String },
    // The names of all SkyBlock items by ID.
    ItemNames,
    // The prices of all bazaar products.
    Bazaar,
    // The lowest BIN of all items on the auction house, from a service that is not Hypixel's.
    LowestBins,
    // The prices of SkyHelper, and Hypixel's list of all items with what its scripts read of
    // each one. They go to the engine, so the core gets an empty body for a good read.
    NetworthPrices,
    NetworthItems,
    // The families of the bestiary with their mob IDs, from a repository on GitHub.
    BestiaryFamilies,
    // The SkyBlock collections with the amounts that their tiers need.
    Collections,
    // A player UUID, for the player's coleweight from ninjune.dev.
    Coleweight(PlayerUuid),
    // The weights of the first 5,000 places on the leaderboard of ninjune.dev.
    ColeweightLeaderboard,
    // What a coleweight counts for each thing that a player does, from ninjune.dev.
    ColeweightCosts,
}

// Where a fetch goes, which picks its rate policy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    Mojang,
    // The Hypixel API with one of the two keys.
    Hypixel,
    // Hypixel news needs no API key, so no rate policy holds it.
    News,
    // An outside service, whose commands fail while it throttles the bridge.
    Soopy,
    // The item names and the price tables. They need no API key, and the prices send each one at
    // most once a minute.
    Prices,
    // A list that a lookup reads on demand and keeps for a day. It needs no API key, and the lookup
    // sends it at most once a minute. With what the list holds, as an answer names it.
    Lists(&'static str),
    // An outside service, whose reads fail while it throttles the bridge.
    Coleweight,
}

impl Fetch {
    // In the traces and the logs.
    pub fn name(&self) -> &'static str {
        match self {
            Fetch::UuidOfName(_) => "uuid_of_name",
            Fetch::UuidsOfNames(_) => "uuids_of_names",
            Fetch::NameOfUuid(_) => "name_of_uuid",
            Fetch::Profiles(_) => "profiles",
            Fetch::Player(_) => "player",
            Fetch::OnlineStatus(_) => "online_status",
            Fetch::KeyCheck => "key_check",
            Fetch::GuildKeyCheck => "guild_key_check",
            Fetch::Guild(_) => "guild",
            Fetch::GuildOf(_) => "guild_of",
            Fetch::HypixelStatus => "hypixel_status",
            Fetch::HypixelMaintenance => "hypixel_maintenance",
            Fetch::SkyBlockVersion => "skyblock_version",
            Fetch::Election => "election",
            Fetch::Soopy { .. } => "soopy",
            Fetch::ItemNames => "item_names",
            Fetch::Bazaar => "bazaar",
            Fetch::LowestBins => "lowest_bins",
            Fetch::Museum(_) => "museum",
            Fetch::NetworthPrices => "networth_prices",
            Fetch::NetworthItems => "networth_items",
            Fetch::BestiaryFamilies => "bestiary_families",
            Fetch::Collections => "collections",
            Fetch::Coleweight(_) => "coleweight",
            Fetch::ColeweightLeaderboard => "coleweight_leaderboard",
            Fetch::ColeweightCosts => "coleweight_costs",
        }
    }

    // The player whom the fetch asks about by UUID, for the traces. A name can be any word that a
    // member typed, so a fetch about a name gives none.
    pub fn player_uuid(&self) -> Option<PlayerUuid> {
        match self {
            Fetch::NameOfUuid(uuid)
            | Fetch::Profiles(uuid)
            | Fetch::Player(uuid)
            | Fetch::OnlineStatus(uuid)
            | Fetch::Guild(uuid)
            | Fetch::GuildOf(uuid)
            | Fetch::Coleweight(uuid) => Some(*uuid),
            Fetch::UuidOfName(_)
            | Fetch::UuidsOfNames(_)
            | Fetch::Museum(_)
            | Fetch::KeyCheck
            | Fetch::GuildKeyCheck
            | Fetch::HypixelStatus
            | Fetch::HypixelMaintenance
            | Fetch::SkyBlockVersion
            | Fetch::Election
            | Fetch::Soopy { .. }
            | Fetch::ItemNames
            | Fetch::Bazaar
            | Fetch::LowestBins
            | Fetch::NetworthPrices
            | Fetch::NetworthItems
            | Fetch::BestiaryFamilies
            | Fetch::Collections
            | Fetch::ColeweightLeaderboard
            | Fetch::ColeweightCosts => None,
        }
    }

    pub fn source(&self) -> Source {
        match self {
            Fetch::UuidOfName(_) | Fetch::UuidsOfNames(_) | Fetch::NameOfUuid(_) => Source::Mojang,
            Fetch::HypixelStatus
            | Fetch::HypixelMaintenance
            | Fetch::SkyBlockVersion
            | Fetch::Election => Source::News,
            Fetch::Profiles(_)
            | Fetch::Player(_)
            | Fetch::OnlineStatus(_)
            | Fetch::Museum(_)
            | Fetch::KeyCheck
            | Fetch::GuildKeyCheck
            | Fetch::Guild(_)
            | Fetch::GuildOf(_) => Source::Hypixel,
            Fetch::Soopy { .. } => Source::Soopy,
            Fetch::ItemNames
            | Fetch::Bazaar
            | Fetch::LowestBins
            | Fetch::NetworthPrices
            | Fetch::NetworthItems => Source::Prices,
            Fetch::BestiaryFamilies => Source::Lists("bestiary families"),
            Fetch::Collections => Source::Lists("collections"),
            Fetch::Coleweight(_) | Fetch::ColeweightLeaderboard | Fetch::ColeweightCosts => {
                Source::Coleweight
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Fetched {
    pub fetch: Fetch,
    pub result: Result<ApiResponse, String>,
}

impl Fetched {
    // None for a failed read.
    pub(super) fn body(&self) -> Option<&str> {
        match &self.result {
            Ok(response) if response.status == 200 => Some(&response.body),
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct ApiResponse {
    pub status: u16,
    pub body: String,
    pub rate_limit: Option<RateLimit>,
    // The wait that a throttle's Retry-After header gives.
    pub retry_after: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RateLimit {
    pub remaining: u32,
    pub reset: Duration,
}

pub(super) fn unavailable(fetch: &Fetch) -> String {
    let prices = match fetch {
        Fetch::LowestBins => Some("auction"),
        Fetch::NetworthPrices => Some("networth"),
        _ => None,
    };
    if let Some(prices) = prices {
        return format!("The {prices} prices are not available. Try again later.");
    }
    let api = match fetch.source() {
        Source::Mojang => "Mojang",
        Source::Hypixel | Source::News | Source::Prices => "Hypixel",
        Source::Soopy => return "Soopy didn't answer. Try again later.".into(),
        Source::Lists(entries) => {
            return format!("The list of {entries} is not available. Try again later.");
        }
        Source::Coleweight => {
            return "The coleweight service didn't answer. Try again later.".into();
        }
    };
    format!("The {api} API is not available. Try again later.")
}
