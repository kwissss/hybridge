use std::fs::{OpenOptions, Permissions};
use std::io::Write;
use std::num::NonZeroU64;
use std::os::unix::fs::PermissionsExt;

use serde_json::{Value, json};
use tracing::warn;

use crate::bridge::Link;

const STORE: &str = "/data/links.json";
const STORE_TEMP: &str = "/data/links.json.tmp";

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
    let text = json!({ "links": links }).to_string();
    // The rename replaces the old store in one step, so a crash never leaves half a file.
    let written = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(STORE_TEMP)
        .and_then(|mut file| {
            file.set_permissions(Permissions::from_mode(0o600))?;
            file.write_all(text.as_bytes())
        })
        .and_then(|()| std::fs::rename(STORE_TEMP, STORE));
    if let Err(err) = written {
        warn!(error = %err, "cannot write the link store");
    }
}
