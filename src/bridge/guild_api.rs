use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::PlayerUuid;
use super::guild_ranks::Rank;

// A guild member as the Hypixel API shows them.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiMember {
    pub joined: SystemTime,
    // Hypixel keeps the guild experience of each day for 7 days.
    pub experience: u64,
}

pub type ApiMembers = HashMap<PlayerUuid, ApiMember>;

// The guild of the bridge account.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiGuild {
    pub name: String,
    pub members: ApiMembers,
    // Highest first. Hypixel lists every rank but the Guild Master.
    pub ranks: Vec<Rank>,
}

// Ok(None) for an answer without a guild, such as for a player outside every guild, and Err for
// a body that is not an answer.
pub fn guild_of(body: &str) -> Result<Option<ApiGuild>, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    if json["success"] != Value::Bool(true) {
        return Err(());
    }
    if json["guild"].is_null() {
        return Ok(None);
    }
    let members = json["guild"]["members"].as_array().ok_or(())?;
    let mut ranks: Vec<(u64, Rank)> = json["guild"]["ranks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|rank| Some((rank["priority"].as_u64()?, rank["name"].as_str()?.into())))
        .collect();
    ranks.sort_by_key(|(priority, _)| std::cmp::Reverse(*priority));
    let members = members
        .iter()
        .filter_map(|member| {
            let uuid = member["uuid"].as_str()?.replace('-', "");
            let uuid = PlayerUuid::parse(&uuid.to_ascii_lowercase())?;
            let joined = UNIX_EPOCH + Duration::from_millis(member["joined"].as_u64()?);
            let experience = member["expHistory"]
                .as_object()
                .map_or(0, |days| days.values().filter_map(Value::as_u64).sum());
            Some((uuid, ApiMember { joined, experience }))
        })
        .collect();
    Ok(Some(ApiGuild {
        name: json["guild"]["name"].as_str().unwrap_or_default().into(),
        members,
        ranks: ranks.into_iter().map(|(_, rank)| rank).collect(),
    }))
}
