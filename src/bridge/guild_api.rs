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
    // The guild experience of each of those days.
    pub days: Vec<(Day, u64)>,
}

// A day of guild experience as Hypixel names it, such as 2026-12-21. Only that form parses, so
// days in time order are in text order too.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Day(String);

impl Day {
    pub fn parse(text: &str) -> Option<Self> {
        let digit_or_dash = |(at, byte): (usize, &u8)| match at {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        };
        (text.len() == 10 && text.as_bytes().iter().enumerate().all(digit_or_dash))
            .then(|| Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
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
            let history = member["expHistory"].as_object();
            let experience =
                history.map_or(0, |days| days.values().filter_map(Value::as_u64).sum());
            let days = (history.into_iter().flatten())
                .filter_map(|(day, experience)| Some((Day::parse(day)?, experience.as_u64()?)))
                .collect();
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
    Ok(Some(ApiGuild {
        name: json["guild"]["name"].as_str().unwrap_or_default().into(),
        members,
        ranks: ranks.into_iter().map(|(_, rank)| rank).collect(),
    }))
}
