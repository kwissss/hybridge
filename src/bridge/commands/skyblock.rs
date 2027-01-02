use super::catacombs::catacombs_level;
use super::skills::{skill_experience, skill_levels};
use super::slayer::slayer_levels;
use super::{Argument, Invocation, Kind};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::MemberProfile;

pub(super) const fn choice(
    name: &'static str,
    description: &'static str,
    known: &'static [&'static str],
) -> Argument {
    Argument {
        name,
        description,
        max_length: 16,
        required: false,
        kind: Kind::Word(known),
    }
}

// A word that the command reads itself with `pick`, because it has more names than the help shows or
// is of more than one kind.
pub(super) const fn word(name: &'static str, description: &'static str) -> Argument {
    Argument {
        kind: Kind::Text,
        ..choice(name, description, &[])
    }
}

macro_rules! names {
    ($entries:ident) => {{
        let mut names = [""; $entries.len()];
        let mut at = 0;
        while at < names.len() {
            names[at] = $entries[at].name;
            at += 1;
        }
        names
    }};
}
pub(super) use names;

// The second argument names one entry. A word that names none counts as no word.
pub(super) fn pick<'a, T>(
    invocation: &Invocation,
    entries: &'a [T],
    name: fn(&T) -> &'static str,
) -> Option<&'a T> {
    let wanted = invocation.arguments.get(1)?;
    (entries.iter()).find(|entry| name(entry).eq_ignore_ascii_case(wanted))
}

pub(in crate::bridge) fn level_of(experience: u64, totals: &[u64]) -> usize {
    totals.iter().filter(|&&total| total <= experience).count()
}

pub(super) fn level_list(levels: &[(&str, usize)]) -> String {
    let listed: Vec<String> = levels
        .iter()
        .map(|(name, level)| format!("{name} {level}"))
        .collect();
    listed.join(", ")
}

pub(super) fn level_answer(
    name: &str,
    profile: &MemberProfile,
    xp: Count,
    totals: &[u64],
) -> Answer {
    let level = level_of(xp.number, totals);
    let (label, rest) = match totals.get(level) {
        Some(next) => (format!("XP for level {}", level + 1), next - xp.number),
        None => ("Overflow XP".into(), xp.number - totals[totals.len() - 1]),
    };
    pridge_level(name, profile, level.to_string(), xp, label, rest)
}

// Pridge redraws a line in the exact shape of one of its two level rules as a block.
pub(super) fn pridge_level(
    name: &str,
    profile: &MemberProfile,
    level: String,
    xp: Count,
    label: String,
    rest: u64,
) -> Answer {
    Ok(format!(
        "{name} level for {} ({}): {} | Total XP: {xp} | {label}: {}",
        bold(&profile.player),
        profile.profile,
        bold(level),
        thousands(rest)
    ))
}

// The line of a lookup, or the text of a failure.
pub type Answer = Result<String, String>;

pub(super) fn experience(value: &serde_json::Value) -> u64 {
    value.as_f64().unwrap_or(0.0) as u64
}

// The same, or None for a missing field.
pub(super) fn amount(value: &serde_json::Value) -> Option<u64> {
    value.as_f64().map(|amount| amount as u64)
}

// Hypixel gives such an object no key for a kind that the player has none of. So a missing kind is
// 0 when the object is there.
pub(super) fn kinds<const N: usize>(
    object: &serde_json::Value,
    kinds: [impl AsRef<str>; N],
) -> [Option<u64>; N] {
    kinds.map(|kind| {
        object
            .as_object()
            .map(|_| experience(&object[kind.as_ref()]))
    })
}

pub(super) type Levels = Vec<(&'static str, usize)>;

pub(super) fn average_level(levels: &Levels) -> f64 {
    levels.iter().map(|(_, level)| level).sum::<usize>() as f64 / levels.len() as f64
}

// The levels for the card of a join request, where the Catacombs stop at level 50.
pub fn levels_line(member: &serde_json::Value) -> String {
    let average = skill_experience(member).map(|all| {
        let average = average_level(&skill_levels(member, all));
        format!("Skill average {average:.1}")
    });
    let slayers: Vec<String> = (slayer_levels(member).iter())
        .map(|(_, level)| level.to_string())
        .collect();
    let mut parts: Vec<String> = average.into_iter().collect();
    parts.push(format!("Catacombs {}", catacombs_level(member)));
    parts.push(format!("Slayers {}", slayers.join("/")));
    parts.join(" · ")
}

pub(in crate::bridge) fn api_off(api: &str, player: &str, profile: &str) -> String {
    format!("{player} turned off the {api} API on {profile}.")
}

// For a level above the last one of the game, which the answer shows first.
pub(super) fn with_overflow(level: u64, last: u64) -> String {
    if level <= last {
        return String::new();
    }
    format!(" ({} with overflow)", bold(thousands(level)))
}
