use std::fs::{OpenOptions, Permissions};
use std::io::Write;
use std::num::NonZeroU64;
use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};
use tracing::warn;

use crate::bridge::Link;

const STORE: &str = "/data/links.json";
const STORE_TEMP: &str = "/data/links.json.tmp";
const MUTES: &str = "/data/mutes.json";
const MUTES_TEMP: &str = "/data/mutes.json.tmp";

// A missing or broken store starts without links, so a bad file never stops the bridge.
pub fn load() -> Vec<Link> {
    let Ok(text) = std::fs::read_to_string(STORE) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Value>(&text) else {
        warn!("cannot read the link store, so Hybridge starts without links");
        return Vec::new();
    };
    json["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|link| {
            Some(Link {
                discord: NonZeroU64::new(link["discord"].as_str()?.parse().ok()?)?,
                minecraft: link["minecraft"].as_str()?.to_string(),
            })
        })
        .collect()
}

pub fn save(links: &[Link]) {
    // Discord IDs pass the range of a JavaScript number, so they are written as text.
    let links: Vec<Value> = links
        .iter()
        .map(|link| json!({"discord": link.discord.to_string(), "minecraft": link.minecraft}))
        .collect();
    write(STORE, STORE_TEMP, &json!({ "links": links }).to_string());
}

// The core has no clock of its own, so the file keeps each mute's end as Unix time and the
// core gets the time left.
pub fn load_mutes() -> Vec<(String, Duration)> {
    let now = unix_now();
    let Ok(text) = std::fs::read_to_string(MUTES) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_str::<Value>(&text) else {
        warn!("cannot read the mute store, so Hybridge starts without mutes");
        return Vec::new();
    };
    json["mutes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|mute| {
            let until = mute["until"].as_u64()?;
            let left = until.checked_sub(now).filter(|&left| left > 0)?;
            Some((
                mute["player"].as_str()?.to_string(),
                Duration::from_secs(left),
            ))
        })
        .collect()
}

pub fn save_mutes(mutes: &[(String, Duration)]) {
    let now = unix_now();
    let mutes: Vec<Value> = mutes
        .iter()
        .map(|(player, left)| json!({"player": player, "until": now + left.as_secs()}))
        .collect();
    write(MUTES, MUTES_TEMP, &json!({ "mutes": mutes }).to_string());
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

// The rename replaces the old file in one step, so a crash never leaves half a file.
fn write(path: &str, temp: &str, text: &str) {
    let written = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(temp)
        .and_then(|mut file| {
            file.set_permissions(Permissions::from_mode(0o600))?;
            file.write_all(text.as_bytes())
        })
        .and_then(|()| std::fs::rename(temp, path));
    if let Err(err) = written {
        warn!(error = %err, path, "cannot write the link store");
    }
}
