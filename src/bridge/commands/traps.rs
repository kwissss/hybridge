use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::Definition;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use super::timed_list::{Entry, timed_list};
use crate::bridge::answer_style::{duration, noun, thousands};
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::cards::unix;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::{CommandAnswer, Settings, item_names};

pub const TRAPS: Definition = lookup(
    "traps",
    &["trap", "huntraps"],
    "Huntraps",
    "Show the Huntraps that a player has out",
    |core, invocation, now| {
        let lookup = Lookup::new(&TRAPS, |profile, settings, wall| {
            Ok(traps_answer(profile, settings, wall))
        });
        core.start_lookup(lookup, invocation, now)
    },
);

struct Trap {
    shard: String,
    // None once it caught the shard.
    until: Option<SystemTime>,
}

impl Trap {
    fn of(trap: &Value, wall: SystemTime) -> Option<Self> {
        let shard = item_names::from_id(&format!("SHARD_{}", trap["shard"].as_str()?))?;
        let end = UNIX_EPOCH + Duration::from_millis(experience(&trap["capture_time"]));
        let ready = trap["captured"] == true || end <= wall;
        Some(Self {
            shard: shard.trim_end_matches(" Shard").into(),
            until: (!ready).then_some(end),
        })
    }

    fn entry(&self, wall: SystemTime) -> Entry {
        let shard = &self.shard;
        let Some(end) = self.until else {
            let line = format!("{shard} {}", bold("ready"));
            let post = on_discord(&line);
            return Entry { line, post };
        };
        let left = duration(end.duration_since(wall).unwrap_or_default());
        Entry {
            line: format!("{shard} in {}", bold(left)),
            post: format!("{} <t:{1}:R>, <t:{1}:t>", on_discord(shard), unix(end)),
        }
    }
}

fn traps_answer(profile: &MemberProfile, settings: &Settings, wall: SystemTime) -> CommandAnswer {
    let (player, name) = (&profile.player, &profile.profile);
    let active = profile.member["shards"]["traps"]["active_traps"].as_array();
    let mut traps: Vec<Trap> = (active.into_iter().flatten())
        .filter_map(|trap| Trap::of(trap, wall))
        .collect();
    if traps.is_empty() {
        return CommandAnswer::in_game(format!("{player} ({name}) has no Huntraps out."));
    }
    traps.sort_by_key(|trap| trap.until);
    let count = traps.len() as u64;
    let head = format!(
        "{} ({name}) {} {} out",
        bold(player),
        bold(thousands(count)),
        noun(count, "Huntrap", "Huntraps")
    );
    let entries: Vec<Entry> = traps.iter().map(|trap| trap.entry(wall)).collect();
    timed_list(&head, &entries, settings)
}
