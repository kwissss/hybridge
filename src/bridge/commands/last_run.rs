use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::Definition;
use super::kuudra::KUUDRA_TIERS;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use crate::bridge::answer_style::duration;
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::cards::unix;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::skyblock_election::without_colors;
use crate::bridge::{CommandAnswer, PlayerUuid};

pub const LAST_RUN: Definition = lookup(
    "lastrun",
    &[],
    "Last Run",
    "Show a player's last dungeon or Kuudra run",
    |core, invocation, now| {
        let lookup = Lookup::new(&LAST_RUN, |profile, _, wall| {
            Ok(last_run_answer(profile, wall))
        });
        core.start_lookup(lookup, invocation, now)
    },
);

// What the player ran, or None for a run that is neither a dungeon nor Kuudra.
fn place(run: &Value) -> Option<String> {
    // An older dungeon run has no type.
    match run["type"].as_str().unwrap_or("DUNGEON") {
        "DUNGEON" => {
            let floor = run["dungeon_tier"].as_u64()?;
            match run["dungeon_type"].as_str()? {
                "catacombs" if floor == 0 => Some(format!("the {}", bold("Entrance"))),
                "catacombs" => Some(bold(format!("F{floor}"))),
                "master_catacombs" => Some(bold(format!("M{floor}"))),
                _ => None,
            }
        }
        "KUUDRA" => {
            let id = run["tier_id"].as_str()?;
            // No real run of the lowest tier is known, so either of its names counts.
            let (_, tier) = (KUUDRA_TIERS.iter()).find(|(key, name)| {
                [key, name]
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(id))
            })?;
            Some(bold(format!("{tier} Kuudra")))
        }
        _ => None,
    }
}

// "Alex (Mage 50)" for "Alex: Mage (50)", "Alex (Specialist)" for "Alex: Specialist", and "Alex" for
// a name with anything else after the colon.
fn teammate(display_name: &str) -> String {
    let text = without_colors(display_name);
    let Some((name, role)) = text.split_once(": ") else {
        return text.trim_end_matches(':').into();
    };
    let (class, level) = (role.strip_suffix(')'))
        .and_then(|role| role.split_once(" ("))
        .unwrap_or((role, ""));
    let usual = class.chars().all(|c| c.is_alphabetic() || c == ' ')
        && level.chars().all(|c| c.is_ascii_digit());
    if !usual {
        return name.into();
    }
    format!("{name} ({})", format!("{class} {level}").trim_end())
}

fn others(run: &Value, player: PlayerUuid) -> Vec<String> {
    (run["participants"].as_array().into_iter().flatten())
        .filter(|other| {
            let uuid = other["player_uuid"].as_str().unwrap_or_default();
            PlayerUuid::parse(&uuid.replace('-', "")) != Some(player)
        })
        .filter_map(|other| other["display_name"].as_str())
        .map(teammate)
        .collect()
}

fn last_run_answer(profile: &MemberProfile, wall: SystemTime) -> CommandAnswer {
    let player = &profile.player;
    let runs = profile.member["dungeons"]["treasures"]["runs"].as_array();
    let last = (runs.into_iter().flatten())
        .filter_map(|run| Some((experience(&run["completion_ts"]), place(run)?, run)))
        .max_by_key(|(ended, ..)| *ended);
    let Some((ended, place, run)) = last else {
        let none = format!("No recent run found for {player} ({}).", profile.profile);
        return CommandAnswer::in_game(none);
    };
    let others = others(run, profile.uuid);
    let team = if others.is_empty() {
        "alone".into()
    } else {
        format!("with {}", others.join(", "))
    };
    let ended = UNIX_EPOCH + Duration::from_millis(ended);
    let ago = duration(wall.duration_since(ended).unwrap_or_default());
    let line = format!("{} ran {place} {team}", bold(player));
    let post = format!("{}, <t:{}:R>", on_discord(&line), unix(ended));
    CommandAnswer::in_game(format!("{line}, {ago} ago")).posted_as(post)
}
