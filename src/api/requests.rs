use reqwest::Url;

use crate::bridge::{Fetch, HypixelKey};

pub(super) const HYPIXEL: &str = "api.hypixel.net";
const MOJANG: &str = "api.minecraftservices.com";
const FORUM: &str = "hypixel.net";
const STATUS: &str = "status.hypixel.net";
const PATCH_NOTES: &str = "/forums/skyblock-patch-notes.158/index.rss";
const COLEWEIGHT: &str = "ninjune.dev";
const GITHUB: &str = "raw.githubusercontent.com";
const GITHUB_API: &str = "api.github.com";

pub(super) struct OutsideRequest {
    pub method: Method,
    pub url: Url,
    // The path without the query and the player, so the metric has few series.
    pub template: String,
    pub carries: Carries,
}

#[derive(Debug, PartialEq)]
pub(super) enum Method {
    Get,
    // With a JSON body.
    Post(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Carries {
    ApiKey(HypixelKey),
    UserAgent,
    Neither,
}

// The core checks a player's name and a UUID, so both are safe in a URL path.
pub(super) fn request(fetch: &Fetch, key: HypixelKey, lowest_bins: &Url) -> OutsideRequest {
    match fetch {
        Fetch::UuidOfName(name) => get(
            address(MOJANG, &format!("/minecraft/profile/lookup/name/{name}")),
            "/minecraft/profile/lookup/name/{name}",
            Carries::Neither,
        ),
        Fetch::UuidsOfNames(names) => OutsideRequest {
            method: Method::Post(serde_json::to_string(names).expect("names serialize to JSON")),
            ..fixed(
                MOJANG,
                "/minecraft/profile/lookup/bulk/byname",
                Carries::Neither,
            )
        },
        Fetch::NameOfUuid(uuid) => get(
            address(MOJANG, &format!("/minecraft/profile/lookup/{uuid}")),
            "/minecraft/profile/lookup/{uuid}",
            Carries::Neither,
        ),
        Fetch::Profiles(uuid) => get(
            address(HYPIXEL, &format!("/v2/skyblock/profiles?uuid={uuid}")),
            "/v2/skyblock/profiles",
            Carries::ApiKey(key),
        ),
        Fetch::Player(uuid) => get(
            address(HYPIXEL, &format!("/v2/player?uuid={uuid}")),
            "/v2/player",
            Carries::ApiKey(key),
        ),
        Fetch::OnlineStatus(uuid) => get(
            address(HYPIXEL, &format!("/v2/status?uuid={uuid}")),
            "/v2/status",
            Carries::ApiKey(key),
        ),
        Fetch::Museum(profile) => get(
            address(HYPIXEL, &format!("/v2/skyblock/museum?profile={profile}")),
            "/v2/skyblock/museum",
            Carries::ApiKey(key),
        ),
        Fetch::Garden(profile) => get(
            address(HYPIXEL, &format!("/v2/skyblock/garden?profile={profile}")),
            "/v2/skyblock/garden",
            Carries::ApiKey(key),
        ),
        Fetch::Bingo(uuid) => get(
            address(HYPIXEL, &format!("/v2/skyblock/bingo?uuid={uuid}")),
            "/v2/skyblock/bingo",
            Carries::ApiKey(key),
        ),
        // The smallest Hypixel endpoint that needs a key.
        Fetch::KeyCheck | Fetch::GuildKeyCheck => {
            fixed(HYPIXEL, "/v2/punishmentstats", Carries::ApiKey(key))
        }
        Fetch::Guild(uuid) | Fetch::GuildOf(uuid) => get(
            address(HYPIXEL, &format!("/v2/guild?player={uuid}")),
            "/v2/guild",
            Carries::ApiKey(key),
        ),
        Fetch::GuildByName(name) => get(guild_address(name), "/v2/guild", Carries::ApiKey(key)),
        Fetch::HypixelStatus => fixed(STATUS, "/api/v2/incidents.json", Carries::Neither),
        Fetch::HypixelMaintenance => fixed(
            STATUS,
            "/api/v2/scheduled-maintenances.json",
            Carries::Neither,
        ),
        Fetch::SkyBlockVersion => fixed(HYPIXEL, "/v2/resources/skyblock/skills", Carries::Neither),
        // The newest thread comes first. Without the order, a thread comes back to the top with a
        // later date.
        Fetch::PatchNotes => get(
            address(FORUM, &format!("{PATCH_NOTES}?order=post_date")),
            PATCH_NOTES,
            Carries::UserAgent,
        ),
        Fetch::Election => fixed(HYPIXEL, "/v2/resources/skyblock/election", Carries::Neither),
        Fetch::FireSales => fixed(HYPIXEL, "/v2/skyblock/firesales", Carries::Neither),
        Fetch::BingoEvent => fixed(HYPIXEL, "/v2/resources/skyblock/bingo", Carries::Neither),
        Fetch::ItemNames | Fetch::NetworthItems => {
            fixed(HYPIXEL, "/v2/resources/skyblock/items", Carries::Neither)
        }
        Fetch::NetworthPrices => fixed(
            GITHUB,
            "/SkyHelperBot/Prices/main/pricesV2.json",
            Carries::UserAgent,
        ),
        Fetch::Bazaar => fixed(HYPIXEL, "/v2/skyblock/bazaar", Carries::Neither),
        Fetch::LowestBins => get(lowest_bins.clone(), lowest_bins.path(), Carries::UserAgent),
        Fetch::BestiaryFamilies => fixed(
            GITHUB,
            "/NotEnoughUpdates/NotEnoughUpdates-REPO/master/constants/bestiary.json",
            Carries::UserAgent,
        ),
        Fetch::Collections => fixed(
            HYPIXEL,
            "/v2/resources/skyblock/collections",
            Carries::Neither,
        ),
        // The service takes a UUID as the username.
        Fetch::Coleweight(uuid) => get(
            address(COLEWEIGHT, &format!("/api/coleweight?username={uuid}")),
            "/api/coleweight",
            Carries::UserAgent,
        ),
        Fetch::ColeweightLeaderboard => fixed(
            COLEWEIGHT,
            "/api/coleweight-leaderboard",
            Carries::UserAgent,
        ),
        Fetch::ColeweightCosts => fixed(COLEWEIGHT, "/api/cwinfo", Carries::UserAgent),
        // GitHub refuses a request without a User-Agent.
        Fetch::LatestRelease => fixed(
            GITHUB_API,
            "/repos/kwissss/hybridge/releases/latest",
            Carries::UserAgent,
        ),
    }
}

fn get(url: Url, template: &str, carries: Carries) -> OutsideRequest {
    OutsideRequest {
        method: Method::Get,
        url,
        template: template.into(),
        carries,
    }
}

// For a path that names nobody, which is its own template.
fn fixed(host: &str, path: &str, carries: Carries) -> OutsideRequest {
    get(address(host, path), path, carries)
}

// The name can be any text that a member typed.
fn guild_address(name: &str) -> Url {
    let mut url = address(HYPIXEL, "/v2/guild");
    url.query_pairs_mut().append_pair("name", name);
    // This encoding writes a space as "+", and a "+" of the name as "%2B".
    let query = url.query().map(|query| query.replace('+', "%20"));
    url.set_query(query.as_deref());
    url
}

fn address(host: &str, path: &str) -> Url {
    Url::parse(&format!("https://{host}{path}")).expect("the URL is valid")
}

#[cfg(test)]
mod tests {
    use reqwest::Url;

    use super::{Carries, Method, request};
    use crate::bridge::{Fetch, HypixelKey, PlayerUuid, ProfileId};

    const STEVE: PlayerUuid = PlayerUuid::parse("8667ba71b85a4004af54457a9734eed7").unwrap();

    // The row of each fetch in the table below. A new fetch needs a row there too.
    fn row(fetch: &Fetch) -> usize {
        match fetch {
            Fetch::UuidOfName(_) => 0,
            Fetch::UuidsOfNames(_) => 1,
            Fetch::NameOfUuid(_) => 2,
            Fetch::Profiles(_) => 3,
            Fetch::Player(_) => 4,
            Fetch::KeyCheck => 5,
            Fetch::Guild(_) => 6,
            Fetch::HypixelStatus => 7,
            Fetch::HypixelMaintenance => 8,
            Fetch::SkyBlockVersion => 9,
            Fetch::Election => 10,
            Fetch::ItemNames => 11,
            Fetch::Bazaar => 12,
            Fetch::LowestBins => 13,
            Fetch::Coleweight(_) => 14,
            Fetch::ColeweightLeaderboard => 15,
            Fetch::ColeweightCosts => 16,
            Fetch::OnlineStatus(_) => 17,
            Fetch::BestiaryFamilies => 18,
            Fetch::Collections => 19,
            Fetch::Museum(_) => 20,
            Fetch::NetworthPrices => 21,
            Fetch::NetworthItems => 22,
            Fetch::GuildKeyCheck => 23,
            Fetch::GuildOf(_) => 24,
            Fetch::GuildByName(_) => 25,
            Fetch::Garden(_) => 26,
            Fetch::FireSales => 27,
            Fetch::Bingo(_) => 28,
            Fetch::BingoEvent => 29,
            Fetch::LatestRelease => 30,
            Fetch::PatchNotes => 31,
        }
    }

    #[test]
    fn each_fetch_has_its_request() {
        let lowest_bins = "http://bins.example:8080/lowestbins?type=auction&price=available";
        let table = [
            (
                Fetch::UuidOfName("steve".into()),
                Method::Get,
                "https://api.minecraftservices.com/minecraft/profile/lookup/name/steve",
                "/minecraft/profile/lookup/name/{name}",
                Carries::Neither,
            ),
            (
                Fetch::UuidsOfNames(vec!["steve".into(), "alex".into()]),
                Method::Post(r#"["steve","alex"]"#.into()),
                "https://api.minecraftservices.com/minecraft/profile/lookup/bulk/byname",
                "/minecraft/profile/lookup/bulk/byname",
                Carries::Neither,
            ),
            (
                Fetch::NameOfUuid(STEVE),
                Method::Get,
                "https://api.minecraftservices.com/minecraft/profile/lookup/8667ba71b85a4004af54457a9734eed7",
                "/minecraft/profile/lookup/{uuid}",
                Carries::Neither,
            ),
            (
                Fetch::Profiles(STEVE),
                Method::Get,
                "https://api.hypixel.net/v2/skyblock/profiles?uuid=8667ba71b85a4004af54457a9734eed7",
                "/v2/skyblock/profiles",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::Player(STEVE),
                Method::Get,
                "https://api.hypixel.net/v2/player?uuid=8667ba71b85a4004af54457a9734eed7",
                "/v2/player",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::KeyCheck,
                Method::Get,
                "https://api.hypixel.net/v2/punishmentstats",
                "/v2/punishmentstats",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::Guild(STEVE),
                Method::Get,
                "https://api.hypixel.net/v2/guild?player=8667ba71b85a4004af54457a9734eed7",
                "/v2/guild",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::HypixelStatus,
                Method::Get,
                "https://status.hypixel.net/api/v2/incidents.json",
                "/api/v2/incidents.json",
                Carries::Neither,
            ),
            (
                Fetch::HypixelMaintenance,
                Method::Get,
                "https://status.hypixel.net/api/v2/scheduled-maintenances.json",
                "/api/v2/scheduled-maintenances.json",
                Carries::Neither,
            ),
            (
                Fetch::SkyBlockVersion,
                Method::Get,
                "https://api.hypixel.net/v2/resources/skyblock/skills",
                "/v2/resources/skyblock/skills",
                Carries::Neither,
            ),
            (
                Fetch::Election,
                Method::Get,
                "https://api.hypixel.net/v2/resources/skyblock/election",
                "/v2/resources/skyblock/election",
                Carries::Neither,
            ),
            (
                Fetch::ItemNames,
                Method::Get,
                "https://api.hypixel.net/v2/resources/skyblock/items",
                "/v2/resources/skyblock/items",
                Carries::Neither,
            ),
            (
                Fetch::Bazaar,
                Method::Get,
                "https://api.hypixel.net/v2/skyblock/bazaar",
                "/v2/skyblock/bazaar",
                Carries::Neither,
            ),
            (
                Fetch::LowestBins,
                Method::Get,
                lowest_bins,
                "/lowestbins",
                Carries::UserAgent,
            ),
            (
                Fetch::Coleweight(STEVE),
                Method::Get,
                "https://ninjune.dev/api/coleweight?username=8667ba71b85a4004af54457a9734eed7",
                "/api/coleweight",
                Carries::UserAgent,
            ),
            (
                Fetch::ColeweightLeaderboard,
                Method::Get,
                "https://ninjune.dev/api/coleweight-leaderboard",
                "/api/coleweight-leaderboard",
                Carries::UserAgent,
            ),
            (
                Fetch::ColeweightCosts,
                Method::Get,
                "https://ninjune.dev/api/cwinfo",
                "/api/cwinfo",
                Carries::UserAgent,
            ),
            (
                Fetch::OnlineStatus(STEVE),
                Method::Get,
                "https://api.hypixel.net/v2/status?uuid=8667ba71b85a4004af54457a9734eed7",
                "/v2/status",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::BestiaryFamilies,
                Method::Get,
                "https://raw.githubusercontent.com/NotEnoughUpdates/NotEnoughUpdates-REPO/master/constants/bestiary.json",
                "/NotEnoughUpdates/NotEnoughUpdates-REPO/master/constants/bestiary.json",
                Carries::UserAgent,
            ),
            (
                Fetch::Collections,
                Method::Get,
                "https://api.hypixel.net/v2/resources/skyblock/collections",
                "/v2/resources/skyblock/collections",
                Carries::Neither,
            ),
            (
                Fetch::Museum(ProfileId::parse("22222222-2222-2222-2222-222222222222").unwrap()),
                Method::Get,
                "https://api.hypixel.net/v2/skyblock/museum?profile=22222222222222222222222222222222",
                "/v2/skyblock/museum",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::NetworthPrices,
                Method::Get,
                "https://raw.githubusercontent.com/SkyHelperBot/Prices/main/pricesV2.json",
                "/SkyHelperBot/Prices/main/pricesV2.json",
                Carries::UserAgent,
            ),
            (
                Fetch::NetworthItems,
                Method::Get,
                "https://api.hypixel.net/v2/resources/skyblock/items",
                "/v2/resources/skyblock/items",
                Carries::Neither,
            ),
            (
                Fetch::GuildKeyCheck,
                Method::Get,
                "https://api.hypixel.net/v2/punishmentstats",
                "/v2/punishmentstats",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::GuildOf(STEVE),
                Method::Get,
                "https://api.hypixel.net/v2/guild?player=8667ba71b85a4004af54457a9734eed7",
                "/v2/guild",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::GuildByName("Stone é&player=1+1#50%".into()),
                Method::Get,
                "https://api.hypixel.net/v2/guild?name=Stone%20%C3%A9%26player%3D1%2B1%2350%25",
                "/v2/guild",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::Garden(ProfileId::parse("22222222-2222-2222-2222-222222222222").unwrap()),
                Method::Get,
                "https://api.hypixel.net/v2/skyblock/garden?profile=22222222222222222222222222222222",
                "/v2/skyblock/garden",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::FireSales,
                Method::Get,
                "https://api.hypixel.net/v2/skyblock/firesales",
                "/v2/skyblock/firesales",
                Carries::Neither,
            ),
            (
                Fetch::Bingo(STEVE),
                Method::Get,
                "https://api.hypixel.net/v2/skyblock/bingo?uuid=8667ba71b85a4004af54457a9734eed7",
                "/v2/skyblock/bingo",
                Carries::ApiKey(HypixelKey::Application),
            ),
            (
                Fetch::BingoEvent,
                Method::Get,
                "https://api.hypixel.net/v2/resources/skyblock/bingo",
                "/v2/resources/skyblock/bingo",
                Carries::Neither,
            ),
            (
                Fetch::LatestRelease,
                Method::Get,
                "https://api.github.com/repos/kwissss/hybridge/releases/latest",
                "/repos/kwissss/hybridge/releases/latest",
                Carries::UserAgent,
            ),
            (
                Fetch::PatchNotes,
                Method::Get,
                "https://hypixel.net/forums/skyblock-patch-notes.158/index.rss?order=post_date",
                "/forums/skyblock-patch-notes.158/index.rss",
                Carries::UserAgent,
            ),
        ];
        let address = Url::parse(lowest_bins).unwrap();
        for (at, (fetch, method, url, template, carries)) in table.into_iter().enumerate() {
            assert_eq!(row(&fetch), at, "{fetch:?}");
            let with_guild_key = request(&fetch, HypixelKey::Guild, &address);
            let request = request(&fetch, HypixelKey::Application, &address);
            assert_eq!(request.method, method, "{fetch:?}");
            assert_eq!(request.url.as_str(), url, "{fetch:?}");
            assert_eq!(request.template, template, "{fetch:?}");
            assert_eq!(request.carries, carries, "{fetch:?}");
            let carries = match carries {
                Carries::ApiKey(_) => Carries::ApiKey(HypixelKey::Guild),
                other => other,
            };
            assert_eq!(with_guild_key.carries, carries, "{fetch:?}");
        }
    }
}
