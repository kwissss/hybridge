use serde_json::{Map, Value};

use super::commands::level::skyblock_level;
use super::{PlayerUuid, ProfileId};

// What a lookup of a player needs of another member of their co-op.
#[derive(Clone)]
pub struct OtherMember {
    // Null where Hypixel gives none, such as for a member who left.
    pub collection: Value,
    pub unlocked_collection_tiers: Value,
}

// A player's data on their selected SkyBlock profile, and their best level.
pub(super) struct Profile {
    // The profile's name, such as Apple.
    pub name: String,
    // None for an answer without a valid one.
    pub id: Option<ProfileId>,
    // The member's object in Hypixel's profile, which each reader takes its fields from.
    pub member: Value,
    // The bank that the profile's members share, or None while the profile hides it.
    pub bank: Option<u64>,
    pub others: Vec<OtherMember>,
    // The highest SkyBlock level among the player's active profiles, for each check of a level.
    // The selected profile can be a new or a Bingo one.
    pub best_level: u64,
    // The member's object in the profile that has the best level.
    pub best_member: Value,
}

pub(super) enum Profiles {
    NotAList,
    NoProfile,
    Found(Box<Profile>),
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

pub(super) fn profiles_of(body: &str, uuid: PlayerUuid) -> Profiles {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Profiles::NotAList;
    };
    let profiles = match &json["profiles"] {
        _ if json["success"] != Value::Bool(true) => return Profiles::NotAList,
        Value::Null => return Profiles::NoProfile,
        Value::Array(profiles) => profiles,
        _ => return Profiles::NotAList,
    };
    // A member who left a co-op keeps a deleted member profile.
    let active = profiles.iter().filter(|profile| {
        let member = &profile["members"][uuid.as_str()];
        member.is_object() && member["profile"]["deletion_notice"].is_null()
    });
    let profile = active
        .clone()
        .find(|profile| profile["selected"] == Value::Bool(true))
        .or_else(|| active.clone().next());
    let Some(profile) = profile else {
        return Profiles::NoProfile;
    };
    let member_of = |profile: &Value| profile["members"][uuid.as_str()].clone();
    // Of two profiles with the same level, the one that the lookup commands read counts.
    let best = active
        .map(|other| {
            let level = skyblock_level(&other["members"][uuid.as_str()]);
            (level, std::ptr::eq(other, profile), other)
        })
        .max_by_key(|(level, looked_up, _)| (*level, *looked_up));
    let (best_level, _, best) = best.unwrap_or((0, true, profile));
    let name = profile["cute_name"]
        .as_str()
        .unwrap_or("an unnamed profile");
    Profiles::Found(Box::new(Profile {
        name: name.to_string(),
        id: profile["profile_id"].as_str().and_then(ProfileId::parse),
        member: member_of(profile),
        bank: profile["banking"]["balance"]
            .as_f64()
            .map(|balance| balance as u64),
        others: (profile["members"].as_object().into_iter().flatten())
            .filter(|(member, _)| *member != uuid.as_str())
            .map(|(_, member)| OtherMember {
                collection: member["collection"].clone(),
                unlocked_collection_tiers: member["player_data"]["unlocked_coll_tiers"].clone(),
            })
            .collect(),
        best_level,
        best_member: member_of(best),
    }))
}
