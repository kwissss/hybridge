// The kills and the deaths of a player for one family or one area of the bestiary. Pridge redraws a
// line in the exact shape of its rules as a block, and it reads the counts and the KDR as numbers
// without commas.
use std::cmp::Reverse;
use std::ops::Range;

use serde_json::Value;

use super::bestiary::BESTIARY;
use super::skyblock::{experience, level_of};
use crate::bridge::answer_style::{plural, thousands};
use crate::bridge::bestiary::{Area, Family};
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::gains::{Count, Numbers, line_and_text};
use crate::bridge::lookup_answers::MemberProfile;
use crate::bridge::{CommandAnswer, Settings, answer_pages};

struct Score<'a> {
    family: &'a Family,
    kills: u64,
    deaths: u64,
}

fn kdr(kills: u64, deaths: u64) -> Option<String> {
    (deaths > 0).then(|| format!("{:.2}", kills as f64 / deaths as f64))
}

impl Score<'_> {
    // As one of the families of an area.
    fn entry(&self) -> String {
        let Score { kills, deaths, .. } = self;
        let kdr = kdr(*kills, *deaths).map(|kdr| format!(" ({kdr})"));
        bold(format!("{kills}/{deaths}")) + &kdr.unwrap_or_default()
    }
}

// The kills or the deaths by the mobs of the family. Hypixel leaves out a mob with none.
fn sum(member: &Value, counts: &str, family: &Family) -> Option<u64> {
    let counts = member["bestiary"][counts].as_object()?;
    let of_mob = |mob| counts.get(mob).map_or(0, experience);
    Some(family.mobs.iter().map(of_mob).sum())
}

// Each 10 tiers over all families are one. None for a profile without kills.
pub fn milestone(member: &Value, families: &[Family]) -> Option<u64> {
    let tiers = families.iter().map(|family| {
        let kills = sum(member, "kills", family)?;
        Some(level_of(kills, &family.tiers) as u64)
    });
    Some(tiers.sum::<Option<u64>>()? / 10)
}

fn scores<'a>(profile: &MemberProfile, families: &'a [Family]) -> Vec<Score<'a>> {
    let sum = |counts, family| sum(&profile.member, counts, family).unwrap_or(0);
    (families.iter())
        .map(|family| Score {
            family,
            kills: sum("kills", family),
            deaths: sum("deaths", family),
        })
        .filter(|score| score.kills > 0 || score.deaths > 0)
        .collect()
}

fn nothing(profile: &MemberProfile, name: &str) -> CommandAnswer {
    let (player, profile) = (&profile.player, &profile.profile);
    CommandAnswer::in_game(format!(
        "{player} ({profile}) has no {name} kills or deaths."
    ))
}

pub fn family_numbers(member: &Value, families: &[Family]) -> Numbers {
    (families.iter())
        .flat_map(|family| ["kills", "deaths"].map(|counts| sum(member, counts, family)))
        .collect()
}

// The families are those with the name that the member asked for. The one with the most kills counts.
pub fn family_answer(
    profile: &MemberProfile,
    families: &[Family],
    counts: &[Count],
    settings: &Settings,
) -> Result<CommandAnswer, String> {
    let shown = (families.iter().zip(counts.chunks(2)))
        .max_by_key(|(_, counts)| (counts[0].number, counts[1].number))
        .filter(|(_, counts)| counts.iter().any(|count| count.number > 0));
    let Some((family, counts)) = shown else {
        return Ok(nothing(profile, &families[0].name));
    };
    let mut name = family.name.clone();
    if families.len() > 1 {
        name.push_str(&format!(" ({})", family.area));
    }
    let (kills, deaths) = (counts[0].number, counts[1].number);
    // Pridge reads the kills of a family without deaths as a number, so they have no gain.
    let game_shows = |line: &str| deaths > 0 && profile.line_fits(line, settings);
    let (line, text) = line_and_text(counts, game_shows, |counts| {
        let mut line = format!(
            "{name} data for {} ({}) k/d (kdr): {}",
            bold(&profile.player),
            profile.profile,
            kills_and_deaths(counts)
        );
        if let Some(kdr) = kdr(kills, deaths).filter(|_| kills > 0) {
            line.push_str(&format!(" ({})", bold(kdr)));
        }
        Ok(line)
    })?;
    let post = format!("{text}\n-# {}", tier(kills, &family.tiers));
    Ok(CommandAnswer::in_game(line).posted_as(post))
}

fn kills_and_deaths(counts: &[Count]) -> String {
    if counts.iter().all(|count| count.gain().is_empty()) {
        return bold(format!("{}/{}", counts[0].number, counts[1].number));
    }
    let [kills, deaths] = [counts[0], counts[1]].map(|count| bold(count.number) + &count.gain());
    format!("{kills}/{deaths}")
}

// "Tier 7 of 15, 39 kills to tier 8"
fn tier(kills: u64, tiers: &[u64]) -> String {
    let tier = level_of(kills, tiers);
    let reached = format!("Tier {tier} of {}", tiers.len());
    match tiers.get(tier) {
        Some(next) => {
            let left = next - kills;
            let noun = if left == 1 { "kill" } else { "kills" };
            format!("{reached}, {} {noun} to tier {}", thousands(left), tier + 1)
        }
        None => reached,
    }
}

pub fn area_answer(
    profile: &MemberProfile,
    area: &Area,
    page: usize,
    settings: &Settings,
) -> CommandAnswer {
    let mut scores = scores(profile, &area.families);
    if scores.is_empty() {
        return nothing(profile, &area.name);
    }
    scores.sort_by_key(|score| Reverse(score.kills));
    let head = format!(
        "{} bestiary for {} ({}) k/d (kdr):",
        area.name,
        bold(&profile.player),
        profile.profile
    );
    let line = |shown: Range<usize>| {
        (scores[shown].iter()).fold(head.clone(), |line, score| {
            format!(
                "{line} {} {}",
                pridge_name(&score.family.name),
                score.entry()
            )
        })
    };
    let pages = answer_pages::cut(scores.len(), |shown| {
        profile.line_fits(&line(shown), settings)
    });
    let Some(shown) = pages.get(page - 1).cloned() else {
        return CommandAnswer::in_game(format!(
            "{} ({}) has only {} for {}.",
            profile.player,
            profile.profile,
            plural(pages.len() as u64, "page"),
            area.name
        ));
    };
    let mut post = on_discord(&head);
    for score in &scores[shown.clone()] {
        let entry = format!("{} {}", score.family.name, score.entry());
        post.push('\n');
        post.push_str(&on_discord(&entry));
    }
    let left = scores.len() - shown.end;
    if left > 0 {
        let next = format!(
            "{}{} {} {} {}",
            settings.command_prefix(),
            BESTIARY.aliases[0],
            profile.player,
            area.name.to_lowercase(),
            page + 1
        );
        let families = if left == 1 { "family" } else { "families" };
        post.push_str(&format!(
            "\n-# {} shows more, {left} {families} left",
            OutsideText::from(next)
        ));
    }
    CommandAnswer::in_game(line(shown)).posted_as(post)
}

// Pridge reads only ASCII letters, digits, and spaces as the name of a family in an area.
fn pridge_name(name: &str) -> String {
    let name = name.replace(['\'', '’'], "");
    let words = name.split(|character: char| !character.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}
