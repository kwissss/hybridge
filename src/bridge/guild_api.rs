use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::PlayerUuid;
use super::discord_text::OutsideText;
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

// The guild of any player, with the player's place in it.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerGuild {
    pub name: OutsideText,
    pub members: usize,
    // None when Hypixel does not say.
    pub rank: Option<Rank>,
    pub joined: Option<SystemTime>,
}

fn uuid_of(member: &Value) -> Option<PlayerUuid> {
    let uuid = member["uuid"].as_str()?.replace('-', "");
    PlayerUuid::parse(&uuid.to_ascii_lowercase())
}

fn joined_at(member: &Value) -> Option<SystemTime> {
    Some(UNIX_EPOCH + Duration::from_millis(member["joined"].as_u64()?))
}

// Other people write these names, and a line break in one would start a new line.
fn on_one_line(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

// Ok(None) for a player in no guild, and Err for a body that is not an answer.
pub fn player_guild_of(body: &str, player: PlayerUuid) -> Result<Option<PlayerGuild>, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    if json["success"] != Value::Bool(true) {
        return Err(());
    }
    let guild = json.get("guild").ok_or(())?;
    if guild.is_null() {
        return Ok(None);
    }
    let members = guild["members"].as_array().ok_or(())?;
    let member = (members.iter()).find(|member| uuid_of(member) == Some(player));
    Ok(Some(PlayerGuild {
        name: on_one_line(guild["name"].as_str().ok_or(())?)
            .as_str()
            .into(),
        members: members.len(),
        rank: member.and_then(|member| Some(on_one_line(member["rank"].as_str()?).into())),
        joined: member.and_then(joined_at),
    }))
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
            let uuid = uuid_of(member)?;
            let joined = joined_at(member)?;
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
