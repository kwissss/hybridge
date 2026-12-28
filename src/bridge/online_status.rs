use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

// The names of the games and of SkyBlock's places, from
// https://api.hypixel.net/v2/resources/games.
const GAMES: [(&str, &str); 30] = [
    ("QUAKECRAFT", "Quakecraft"),
    ("SKYCLASH", "SkyClash"),
    ("BUILD_BATTLE", "Build Battle"),
    ("UHC", "UHC Champions"),
    ("LEGACY", "Classic Games"),
    ("SKYBLOCK", "SkyBlock"),
    ("HOUSING", "Housing"),
    ("MCGO", "Cops and Crims"),
    ("WOOL_GAMES", "Wool Games"),
    ("SURVIVAL_GAMES", "Blitz Survival Games"),
    ("BATTLEGROUND", "Warlords"),
    ("MURDER_MYSTERY", "Murder Mystery"),
    ("ARCADE", "Arcade"),
    ("ARENA", "Arena Brawl"),
    ("TNTGAMES", "The TNT Games"),
    ("WALLS", "Walls"),
    ("SKYWARS", "SkyWars"),
    ("VAMPIREZ", "VampireZ"),
    ("PROTOTYPE", "Prototype"),
    ("WALLS3", "Mega Walls"),
    ("BEDWARS", "Bed Wars"),
    ("PAINTBALL", "Paintball"),
    ("SUPER_SMASH", "Smash Heroes"),
    ("SMP", "SMP"),
    ("REPLAY", "Replay"),
    ("TRUE_COMBAT", "Crazy Walls"),
    ("PIT", "Pit"),
    ("SPEED_UHC", "Speed UHC"),
    ("DUELS", "Duels"),
    ("GINGERBREAD", "Turbo Kart Racers"),
];

const SKYBLOCK_PLACES: [(&str, &str); 20] = [
    ("fishing_1", "Backwater Bayou"),
    ("farming_1", "The Farming Islands"),
    ("crystal_hollows", "Crystal Hollows"),
    ("foraging_2", "Galatea"),
    ("winter", "Jerry's Workshop"),
    ("foraging_1", "The Park"),
    ("dark_auction", "Dark Auction"),
    ("dungeon", "Dungeons"),
    ("combat_3", "The End"),
    // The list spells it wrong, so both spellings count.
    ("crismon_isle", "Crimson Isle"),
    ("crimson_isle", "Crimson Isle"),
    ("hub", "Hub"),
    ("instanced", "Kuudra's Hollow"),
    ("dynamic", "Private Island"),
    ("mining_3", "Dwarven Mines"),
    ("garden", "The Garden"),
    ("mining_1", "Golemforge"),
    ("combat_2", "Blazing Fortress"),
    ("mining_2", "Deep Caverns"),
    ("combat_1", "Spider's Den"),
];

#[derive(Clone)]
pub(super) struct Place {
    pub game: &'static str,
    // Only for SkyBlock, such as Crimson Isle.
    pub island: Option<&'static str>,
}

// What the Hypixel API's status of a player says.
pub(super) enum Session {
    // None for a game that the table does not have.
    Online(Option<Place>),
    // Also for a player who hides their online status.
    Offline,
}

// What the Hypixel API's data of a player says about their last logout.
#[derive(Clone)]
pub(super) enum LastLogout {
    At(SystemTime),
    // The last login of a player who has no logout, because Hypixel stored none in its first years.
    OnlyLogin(SystemTime),
    // The player hides their online status.
    Hidden,
    NeverPlayed,
}

impl Session {
    // None for a body that is no status.
    pub(super) fn read(body: &str) -> Option<Self> {
        let session = &successful(body)?["session"];
        if !session["online"].as_bool()? {
            return Some(Session::Offline);
        }
        let game = session["gameType"].as_str();
        Some(Session::Online(game.and_then(|game| {
            Some(Place {
                game: name_of(&GAMES, game)?,
                island: (session["mode"].as_str())
                    .filter(|_| game == "SKYBLOCK")
                    .and_then(|mode| name_of(&SKYBLOCK_PLACES, mode)),
            })
        })))
    }
}

impl LastLogout {
    // None for a body that is no player data.
    pub(super) fn read(body: &str) -> Option<Self> {
        let player = &successful(body)?["player"];
        if player.is_null() {
            return Some(LastLogout::NeverPlayed);
        }
        let time = |field: &str| {
            let at = player[field].as_u64()?;
            Some(UNIX_EPOCH + Duration::from_millis(at))
        };
        // A player who hides their online status has neither.
        Some(match (time("lastLogout"), time("lastLogin")) {
            (Some(at), _) => LastLogout::At(at),
            (None, Some(at)) => LastLogout::OnlyLogin(at),
            (None, None) => LastLogout::Hidden,
        })
    }
}

fn successful(body: &str) -> Option<Value> {
    let json: Value = serde_json::from_str(body).ok()?;
    (json["success"] == Value::Bool(true)).then_some(json)
}

fn name_of(names: &[(&str, &'static str)], id: &str) -> Option<&'static str> {
    (names.iter())
        .find(|(known, _)| *known == id)
        .map(|(_, name)| *name)
}
