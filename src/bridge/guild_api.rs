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
    // The guild experience of each of those days, by the date as Hypixel gives it.
    pub days: Vec<(String, u64)>,
}

pub type ApiMembers = HashMap<PlayerUuid, ApiMember>;

// The guild of the bridge account.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiGuild {
    pub members: ApiMembers,
    // Highest first. Hypixel lists every rank but the Guild Master.
    pub ranks: Vec<Rank>,
}

// None for an answer without a guild, such as for a player outside every guild.
pub fn guild_of(body: &str) -> Option<ApiGuild> {
    let json: Value = serde_json::from_str(body).ok()?;
    if json["success"] != Value::Bool(true) {
        return None;
    }
    let members = json["guild"]["members"].as_array()?;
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
            let days: Vec<(String, u64)> = member["expHistory"]
                .as_object()
                .into_iter()
                .flatten()
                .filter_map(|(day, experience)| Some((day.clone(), experience.as_u64()?)))
                .collect();
            let experience = days.iter().map(|(_, experience)| experience).sum();
            Some((
                uuid,
                ApiMember {
                    joined,
                    experience,
                    days,
                },
            ))
        })
        .collect();
    Some(ApiGuild {
        members,
        ranks: ranks.into_iter().map(|(_, rank)| rank).collect(),
    })
}
