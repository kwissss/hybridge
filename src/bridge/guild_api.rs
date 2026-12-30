use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::PlayerUuid;
use super::discord_text::OutsideText;
use super::guild_ranks::{GUILD_MASTER, Rank};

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

// Any guild, as a question by its name finds it.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedGuild {
    pub name: OutsideText,
    pub tag: Option<OutsideText>,
    pub level: u64,
    pub created: SystemTime,
    pub members: usize,
    pub master: Option<PlayerUuid>,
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

// Ok(None) for a name that no guild has, and Err for a body that is not an answer.
pub fn named_guild_of(body: &str) -> Result<Option<NamedGuild>, ()> {
    let json: Value = serde_json::from_str(body).map_err(|_| ())?;
    if json["success"] != Value::Bool(true) {
        return Err(());
    }
    let guild = json.get("guild").ok_or(())?;
    if guild.is_null() {
        return Ok(None);
    }
    let members = guild["members"].as_array().ok_or(())?;
    let created = guild["created"].as_u64().ok_or(())?;
    let tag = on_one_line(guild["tag"].as_str().unwrap_or_default());
    Ok(Some(NamedGuild {
        name: on_one_line(guild["name"].as_str().ok_or(())?)
            .as_str()
            .into(),
        tag: (!tag.is_empty()).then(|| tag.as_str().into()),
        level: level_of(guild["exp"].as_u64().ok_or(())?),
        created: UNIX_EPOCH + Duration::from_millis(created),
        members: members.len(),
        master: (members.iter())
            .find(|member| member["rank"] == GUILD_MASTER)
            .and_then(uuid_of),
    }))
}

// The experience that each of the first levels of a guild needs, and each level after them.
const FIRST_LEVELS: [u64; 13] = [
    100_000, 150_000, 250_000, 500_000, 750_000, 1_000_000, 1_250_000, 1_500_000, 2_000_000,
    2_500_000, 2_500_000, 2_500_000, 2_500_000,
];
const LATER_LEVEL: u64 = 3_000_000;

fn level_of(experience: u64) -> u64 {
    let mut rest = experience;
    for (level, needed) in (0..).zip(FIRST_LEVELS) {
        if rest < needed {
            return level;
        }
        rest -= needed;
    }
    FIRST_LEVELS.len() as u64 + rest / LATER_LEVEL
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
