// What the player history keeps of an answer of the Hypixel API. A trimmed answer keeps its outer
// shape, so the readers of player_api.rs read a record as they read the answer.
use serde_json::{Map, Value};

use super::player_api::{Profiles, achievements_of, garden_of, museums_of, profiles_of};
use super::{Fetch, PlayerUuid, ProfileId};

// Mostly the data of items, which has no number that a command shows.
const LONGEST_TEXT: usize = 256;

// The names of the player and when they were online, which the history must not hold.
const PERSONAL: [&str; 7] = [
    "displayname",
    "playername",
    "knownAliases",
    "knownAliasesLower",
    "socialMedia",
    "lastLogin",
    "lastLogout",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RecordKind {
    Profile,
    Player,
    Museum,
    Garden,
}

impl RecordKind {
    // The word that the file stores.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Player => "player",
            Self::Museum => "museum",
            Self::Garden => "garden",
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct PlayerRecord {
    pub kind: RecordKind,
    // None for what the members of a profile share.
    pub player: Option<PlayerUuid>,
    // None for what counts over all profiles.
    pub profile: Option<ProfileId>,
    // JSON.
    pub data: String,
}

// None for an answer without data, or one that its reader refuses.
pub fn player_records(fetch: &Fetch, body: &str) -> Vec<PlayerRecord> {
    let (kind, player, profile) = match *fetch {
        Fetch::Profiles(player) => return profile_records(body, player),
        Fetch::Player(player) if achievements_of(body).is_ok() => {
            (RecordKind::Player, Some(player), None)
        }
        Fetch::Museum(profile) if museums_of(body).is_some_and(|shown| !shown.is_empty()) => {
            (RecordKind::Museum, None, Some(profile))
        }
        Fetch::Garden(profile) if matches!(garden_of(body), Ok(Some(_))) => {
            (RecordKind::Garden, None, Some(profile))
        }
        _ => return vec![],
    };
    let Ok(mut json) = serde_json::from_str::<Value>(body) else {
        return vec![];
    };
    if kind == RecordKind::Player {
        let Some(player) = object(&mut json, "/player") else {
            return vec![];
        };
        player.retain(|field, _| !PERSONAL.contains(&field.as_str()));
    }
    drop_long_texts(&mut json);
    vec![PlayerRecord {
        kind,
        player,
        profile,
        data: json.to_string(),
    }]
}

fn profile_records(body: &str, player: PlayerUuid) -> Vec<PlayerRecord> {
    let Ok(mut json) = serde_json::from_str::<Value>(body) else {
        return vec![];
    };
    if json["success"] != Value::Bool(true) {
        return vec![];
    }
    let Value::Array(profiles) = json["profiles"].take() else {
        return vec![];
    };
    (profiles.into_iter())
        .filter_map(|mut profile| {
            trim_profile(&mut profile, player);
            let data = format!(r#"{{"success":true,"profiles":[{profile}]}}"#);
            let Profiles::Found(read) = profiles_of(&data, player) else {
                return None;
            };
            Some(PlayerRecord {
                kind: RecordKind::Profile,
                player: Some(player),
                profile: Some(read.selected_or_first().id?),
                data,
            })
        })
        .collect()
}

fn object<'a>(json: &'a mut Value, path: &str) -> Option<&'a mut Map<String, Value>> {
    json.pointer_mut(path)?.as_object_mut()
}

fn objects<'a>(
    json: &'a mut Value,
    path: &str,
) -> impl Iterator<Item = &'a mut Map<String, Value>> {
    (json.pointer_mut(path).and_then(Value::as_array_mut))
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut)
}

fn trim_profile(profile: &mut Value, player: PlayerUuid) {
    for transaction in objects(profile, "/banking/transactions") {
        transaction.remove("initiator_name");
    }
    for (uuid, member) in object(profile, "/members").into_iter().flatten() {
        if uuid == player.as_str() {
            trim_member(member);
        } else {
            trim_other_member(member);
        }
    }
    drop_long_texts(profile);
}

fn trim_member(member: &mut Value) {
    if let Some(farming) = object(member, "/jacobs_contest") {
        farming.remove("contests");
    }
    for run in objects(member, "/dungeons/treasures/runs") {
        for participant in run
            .get_mut("participants")
            .into_iter()
            .flat_map(|all| objects(all, ""))
        {
            participant.remove("display_name");
        }
    }
}

// Keeps what OtherMember takes.
fn trim_other_member(member: &mut Value) {
    if let Some(member) = member.as_object_mut() {
        member.retain(|part, _| matches!(part.as_str(), "collection" | "player_data"));
    }
    if let Some(data) = object(member, "/player_data") {
        data.retain(|part, _| {
            matches!(part.as_str(), "unlocked_coll_tiers" | "crafted_generators")
        });
    }
}

fn drop_long_texts(json: &mut Value) {
    let kept = |value: &Value| value.as_str().is_none_or(|text| text.len() <= LONGEST_TEXT);
    match json {
        Value::Object(fields) => {
            fields.retain(|_, value| kept(value));
            fields.values_mut().for_each(drop_long_texts);
        }
        Value::Array(items) => {
            items.retain(kept);
            items.iter_mut().for_each(drop_long_texts);
        }
        _ => {}
    }
}
