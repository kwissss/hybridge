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
use crate::bridge::{CommandAnswer, PlayerUuid, Settings};

pub const LAST_RUN: Definition = Definition {
    other_names: &["currentdungeon", "currentkuudra"],
    ..lookup(
        "lastrun",
        &["lr", "currdungeon", "dungeonteam", "dungeonsteam"],
        "Last Run",
        "Show a player's last dungeon or Kuudra run",
        |core, invocation, now| {
            let lookup = Lookup::new(&LAST_RUN, |profile, settings, wall| {
                Ok(last_run_answer(profile, settings, wall))
            });
            core.start_lookup(lookup, invocation, now)
        },
    )
};

// What the player ran, or None for a kind of run or a Kuudra tier that the bridge does not know.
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
// a name with anything else after the colon. None without a name.
fn teammate(display_name: &str) -> Option<String> {
    let text = without_colors(display_name);
    let (name, role) = (text.split_once(": ")).unwrap_or((text.trim_end_matches(':'), ""));
    if name.is_empty() {
        return None;
    }
    let (class, level) = (role.strip_suffix(')'))
        .and_then(|role| role.split_once(" ("))
        .unwrap_or((role, ""));
    let usual = class.chars().all(|c| c.is_alphabetic() || c == ' ')
        && level.chars().all(|c| c.is_ascii_digit());
    if !usual || class.is_empty() {
        return Some(name.into());
    }
    let role = format!("{class} {level}");
    Some(format!("{name} ({})", role.trim_end()))
}

// " alone" or " with Alex (Mage 50)", or nothing while the profile does not tell who was there. It
// names as many teammates as fit, and counts the other ones.
fn team(run: &Value, player: PlayerUuid, fits: impl Fn(&str) -> bool) -> String {
    let participants = run["participants"].as_array();
    let (own, others): (Vec<&Value>, Vec<&Value>) =
        (participants.into_iter().flatten()).partition(|participant| {
            let uuid = participant["player_uuid"].as_str().unwrap_or_default();
            PlayerUuid::parse(&uuid.replace('-', "")) == Some(player)
        });
    if others.is_empty() && !own.is_empty() {
        return " alone".into();
    }
    let named: Vec<String> = (others.iter())
        .filter_map(|other| teammate(other["display_name"].as_str()?))
        .collect();
    if named.is_empty() {
        return String::new();
    }
    let team = |shown: usize| {
        let team = format!(" with {}", named[..shown].join(", "));
        match others.len() - shown {
            0 => team,
            more => format!("{team} and {more} more"),
        }
    };
    (1..=named.len())
        .rev()
        .map(team)
        .find(|team| fits(team))
        .unwrap_or_else(|| team(1))
}

fn last_run_answer(
    profile: &MemberProfile,
    settings: &Settings,
    wall: SystemTime,
) -> CommandAnswer {
    let (player, name) = (&profile.player, &profile.profile);
    let runs = profile.member["dungeons"]["treasures"]["runs"].as_array();
    let last = (runs.into_iter().flatten())
        .map(|run| (experience(&run["completion_ts"]), run))
        .filter(|(ended, _)| *ended > 0)
        .max_by_key(|(ended, _)| *ended);
    let Some((ended, run)) = last else {
        return CommandAnswer::in_game(format!("No recent run found for {player} ({name})."));
    };
    let ended = UNIX_EPOCH + Duration::from_millis(ended);
    let ago = duration(wall.duration_since(ended).unwrap_or_default());
    let line = match place(run) {
        Some(place) => {
            let line = |team: &str| format!("{} ({name}) ran {place}{team}", bold(player));
            // A whole team fits, but not always together with the age of old data.
            let team = team(run, profile.uuid, |team| {
                let whole = format!("{}, {ago} ago", line(team));
                !profile.stands_in() || profile.line_fits(&whole, settings)
            });
            line(&team)
        }
        // An older run would pass for the last one.
        None => format!("{player} ({name}) last ran something that the bridge doesn't know"),
    };
    let post = format!("{}, <t:{}:R>", on_discord(&line), unix(ended));
    CommandAnswer::in_game(format!("{line}, {ago} ago"))
        .posted_as(post)
        .outside()
}
