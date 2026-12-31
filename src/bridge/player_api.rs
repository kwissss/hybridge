use std::cmp::Reverse;

use serde_json::{Map, Value};

use super::commands::level::skyblock_level;
use super::{PlayerUuid, ProfileId};

// What a lookup of a player needs of another member of their co-op.
#[derive(Clone)]
pub struct OtherMember {
    // Null where Hypixel gives none, such as for a member who left.
    pub collection: Value,
    pub unlocked_collection_tiers: Value,
    pub crafted_minions: Value,
}

// A player's data on one of their SkyBlock profiles.
pub(super) struct Profile {
    // The profile's name, such as Apple.
    pub name: String,
    // None for an answer without a valid one.
    pub id: Option<ProfileId>,
    pub level: u64,
    // The member's object in Hypixel's profile, which each reader takes its fields from.
    pub member: Value,
    // The bank that the profile's members share, or None while the profile hides it.
    pub bank: Option<u64>,
    // 0 also for a profile that never bought one.
    pub bought_minion_slots: u64,
    pub others: Vec<OtherMember>,
    selected: bool,
    // None for a classic profile, and for a mode that is not known.
    mode: Option<&'static str>,
}

// What the list of a player's profiles shows of one.
pub struct ListedProfile {
    pub name: String,
    pub level: u64,
    pub selected: bool,
    pub mode: Option<&'static str>,
}

// The profiles that a player did not leave. There is always one.
pub(super) struct ActiveProfiles {
    profiles: Vec<Profile>,
    selected_or_first: usize,
    best: usize,
}

impl ActiveProfiles {
    fn of(profiles: Vec<Profile>) -> Option<Self> {
        // The player can have left the selected profile.
        let selected_or_first = (profiles.iter())
            .position(|profile| profile.selected)
            .unwrap_or(0);
        // Of two profiles with the same level, the one that the lookup commands read counts.
        let (best, _) = (profiles.iter().enumerate())
            .max_by_key(|(at, profile)| (profile.level, *at == selected_or_first))?;
        Some(Self {
            profiles,
            selected_or_first,
            best,
        })
    }

    // The one that a lookup without a profile name reads.
    pub fn selected_or_first(&self) -> &Profile {
        &self.profiles[self.selected_or_first]
    }

    // That one first, in case two profiles have one name.
    pub fn named(&self, name: &str) -> Option<&Profile> {
        std::iter::once(self.selected_or_first())
            .chain(&self.profiles)
            .find(|profile| profile.name == name)
    }

    // The one with the highest SkyBlock level, for each check of a level. The selected profile can
    // be a new or a Bingo one.
    pub fn best(&self) -> &Profile {
        &self.profiles[self.best]
    }

    // The selected one first, and then the highest level.
    pub fn listed(&self) -> Vec<ListedProfile> {
        let mut listed: Vec<ListedProfile> = (self.profiles.iter())
            .map(|profile| ListedProfile {
                name: profile.name.clone(),
                level: profile.level,
                selected: profile.selected,
                mode: profile.mode,
            })
            .collect();
        listed.sort_by_key(|profile| Reverse((profile.selected, profile.level)));
        listed
    }
}

pub(super) enum Profiles {
    NotAList,
    NoProfile,
    Found(Box<ActiveProfiles>),
}

// The Discord name on a Hypixel profile, or Err for a body that is no answer.
pub(super) fn discord_name_of(body: &str) -> Result<Option<String>, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    if json["success"] != Value::Bool(true) {
        return Err(());
    }
    let named = json["player"]["socialMedia"]["links"]["DISCORD"].as_str();
    Ok(named.map(String::from))
}

// What Hypixel counts for a player over all their profiles.
#[derive(Clone, Copy)]
pub(super) struct Achievements {
    // None without a count.
    pub commissions: Option<u64>,
    pub divan_treasures: u64,
}

// Err for a body that is no player data. A player who did none of a kind has no count of it.
pub(super) fn achievements_of(body: &str) -> Result<Achievements, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    let player = json.get("player").ok_or(())?;
    if json["success"] != Value::Bool(true) {
        return Err(());
    }
    let count = |key: &str| player["achievements"][key].as_u64();
    Ok(Achievements {
        commissions: count("skyblock_hard_working_miner"),
        divan_treasures: count("skyblock_divans_treasures").unwrap_or(0),
    })
}

// The museum of each member of a profile, by the member's UUID.
pub(super) fn museums_of(body: &str) -> Option<Map<String, Value>> {
    let mut json: Value = serde_json::from_str(body).ok()?;
    let museums = json.get_mut("members")?.take();
    (json["success"] == Value::Bool(true))
        .then_some(museums)
        .and_then(|museums| match museums {
            Value::Object(museums) => Some(museums),
            _ => None,
        })
}

// The Garden of a profile, which its members share.
#[derive(Clone)]
pub(super) struct Garden {
    pub experience: u64,
    // None without a number.
    pub visitors: Option<u64>,
    pub unique_visitors: u64,
    // By the ID of the crop.
    pub harvested: Value,
    pub crop_upgrades: Value,
}

// The cause that Hypixel gives for a profile without a Garden.
const NO_GARDEN: &str = "No result was found";

// None for a profile without a Garden, or Err for a body that is no answer.
pub(super) fn garden_of(body: &str) -> Result<Option<Garden>, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    if json["success"] == Value::Bool(false) && json["cause"] == NO_GARDEN {
        return Ok(None);
    }
    let garden = &json["garden"];
    if json["success"] != Value::Bool(true) || !garden.is_object() {
        return Err(());
    }
    // A new Garden can come without a number.
    let number = |value: &Value| value.as_f64().map(|number| number as u64);
    let visitors = &garden["commission_data"];
    Ok(Some(Garden {
        experience: number(&garden["garden_experience"]).unwrap_or(0),
        visitors: number(&visitors["total_completed"]),
        unique_visitors: number(&visitors["unique_npcs_served"]).unwrap_or(0),
        harvested: garden["resources_collected"].clone(),
        crop_upgrades: garden["crop_upgrade_levels"].clone(),
    }))
}

// What a player did in one Bingo event.
#[derive(Clone)]
pub(super) struct BingoEntry {
    // The number of the event.
    pub event: u64,
    pub points: u64,
    pub goals: usize,
}

// The cause that Hypixel gives for a player who never played Bingo.
const NO_BINGO: &str = "No bingo data could be found";

// One entry for each Bingo event that the player took part in, or Err for a body that is no answer.
// Hypixel writes 0 points and an empty list of goals, so an entry without them is no answer either.
pub(super) fn bingo_of(body: &str) -> Result<Vec<BingoEntry>, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    if json["success"] == Value::Bool(false) && json["cause"] == NO_BINGO {
        return Ok(vec![]);
    }
    if json["success"] != Value::Bool(true) {
        return Err(());
    }
    let entries = json["events"].as_array().ok_or(())?;
    (entries.iter())
        .map(|entry| {
            Ok(BingoEntry {
                event: entry["key"].as_u64().ok_or(())?,
                points: entry["points"].as_u64().ok_or(())?,
                goals: entry["completed_goals"].as_array().ok_or(())?.len(),
            })
        })
        .collect()
}

pub(super) fn profiles_of(body: &str, uuid: PlayerUuid) -> Profiles {
    let Ok(mut json) = serde_json::from_str::<Value>(body) else {
        return Profiles::NotAList;
    };
    if json["success"] != Value::Bool(true) {
        return Profiles::NotAList;
    }
    let profiles = match json["profiles"].take() {
        Value::Null => return Profiles::NoProfile,
        Value::Array(profiles) => profiles,
        _ => return Profiles::NotAList,
    };
    let active = (profiles.into_iter())
        .filter_map(|profile| active_profile(profile, uuid))
        .collect();
    match ActiveProfiles::of(active) {
        Some(active) => Profiles::Found(Box::new(active)),
        None => Profiles::NoProfile,
    }
}

// Hypixel lists each tier that a member of the profile bought as an entry of its own.
fn bought_minion_slots(profile: &Value) -> u64 {
    (profile["community_upgrades"]["upgrade_states"].as_array())
        .into_iter()
        .flatten()
        .filter(|state| state["upgrade"] == "minion_slots")
        .filter_map(|state| state["tier"].as_u64())
        .max()
        .unwrap_or(0)
}

// The parts move out of the profile, because a player's profiles have several MB.
fn active_profile(mut profile: Value, uuid: PlayerUuid) -> Option<Profile> {
    let mut members = match profile.get_mut("members")?.take() {
        Value::Object(members) => members,
        _ => return None,
    };
    let member = members.remove(uuid.as_str())?;
    // A member who left a co-op keeps a deleted member profile.
    if !member.is_object() || !member["profile"]["deletion_notice"].is_null() {
        return None;
    }
    let taken = |member: &mut Value, path: &str| {
        (member.pointer_mut(path))
            .map(Value::take)
            .unwrap_or_default()
    };
    Some(Profile {
        name: (profile["cute_name"].as_str())
            .unwrap_or("an unnamed profile")
            .to_string(),
        id: profile["profile_id"].as_str().and_then(ProfileId::parse),
        level: skyblock_level(&member),
        member,
        bank: profile["banking"]["balance"]
            .as_f64()
            .map(|balance| balance as u64),
        bought_minion_slots: bought_minion_slots(&profile),
        others: (members.into_iter())
            .map(|(_, mut member)| OtherMember {
                collection: taken(&mut member, "/collection"),
                unlocked_collection_tiers: taken(&mut member, "/player_data/unlocked_coll_tiers"),
                crafted_minions: taken(&mut member, "/player_data/crafted_generators"),
            })
            .collect(),
        selected: profile["selected"] == Value::Bool(true),
        mode: match profile["game_mode"].as_str() {
            Some("ironman") => Some("Ironman"),
            Some("island") => Some("Stranded"),
            Some("bingo") => Some("Bingo"),
            _ => None,
        },
    })
}
