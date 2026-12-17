use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

// A guild member as the Hypixel API shows them.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiMember {
    pub joined: SystemTime,
    // Hypixel keeps the guild experience of each day for 7 days.
    pub experience: u64,
}

// By UUID without dashes, in lowercase.
pub type ApiMembers = HashMap<String, ApiMember>;

// The guild of the bridge account, whose UUID no last seen row keeps.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiGuild {
    pub account: String,
    pub members: ApiMembers,
}

// None for an answer without a guild, such as for a player outside every guild.
pub fn members_of(body: &str) -> Option<ApiMembers> {
    let json: Value = serde_json::from_str(body).ok()?;
    if json["success"] != Value::Bool(true) {
        return None;
    }
    let members = json["guild"]["members"].as_array()?;
    Some(
        members
            .iter()
            .filter_map(|member| {
                let uuid = member["uuid"]
                    .as_str()?
                    .replace('-', "")
                    .to_ascii_lowercase();
                let joined = UNIX_EPOCH + Duration::from_millis(member["joined"].as_u64()?);
                let experience = member["expHistory"]
                    .as_object()
                    .map_or(0, |days| days.values().filter_map(Value::as_u64).sum());
                Some((uuid, ApiMember { joined, experience }))
            })
            .collect(),
    )
}
