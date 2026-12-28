// The kills and the deaths of a player for one family or one area of the bestiary. Pridge redraws a
// line in the exact shape of its rules as a block, and it reads the counts and the KDR as numbers
// without commas.
use std::cmp::Reverse;

use super::skyblock::{experience, level_of};
use crate::bridge::CommandAnswer;
use crate::bridge::answer_style::thousands;
use crate::bridge::bestiary::{Area, Family};
use crate::bridge::bold::{bold, on_discord, without_bold};
use crate::bridge::in_game::GameLine;
use crate::bridge::lookup_answers::MemberProfile;

struct Score<'a> {
    family: &'a Family,
    kills: u64,
    deaths: u64,
}

impl Score<'_> {
    fn count(&self) -> String {
        bold(format!("{}/{}", self.kills, self.deaths))
    }

    // With two decimals, or None without a death.
    fn kdr(&self) -> Option<String> {
        (self.deaths > 0).then(|| format!("{:.2}", self.kills as f64 / self.deaths as f64))
    }

    // As one of the families of an area.
    fn entry(&self) -> String {
        let kdr = self.kdr().map(|kdr| format!(" ({kdr})"));
        self.count() + &kdr.unwrap_or_default()
    }
}

// The families with a kill or a death.
fn scores<'a>(profile: &MemberProfile, families: &'a [Family]) -> Vec<Score<'a>> {
    let bestiary = &profile.member["bestiary"];
    let sum = |counts: &str, family: &Family| -> u64 {
        let of_mob = |mob| experience(&bestiary[counts][mob]);
        family.mobs.iter().map(of_mob).sum()
    };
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

// The families are those with the name that the member asked for. The one with the most kills counts.
pub fn family_answer(profile: &MemberProfile, families: &[Family]) -> CommandAnswer {
    let scores = scores(profile, families);
    let Some(score) = scores
        .iter()
        .max_by_key(|score| (score.kills, score.deaths))
    else {
        return nothing(profile, &families[0].name);
    };
    let mut name = score.family.name.clone();
    if families.len() > 1 {
        name.push_str(&format!(" ({})", score.family.place));
    }
    let mut line = format!(
        "{name} data for {} ({}) k/d (kdr): {}",
        bold(&profile.player),
        profile.profile,
        score.count()
    );
    if let Some(kdr) = score.kdr().filter(|_| score.kills > 0) {
        line.push_str(&format!(" ({})", bold(kdr)));
    }
    let tier = tier(score.kills, &score.family.tiers);
    let post = format!("{}\n-# {tier}", on_discord(&line));
    CommandAnswer::in_game(line).posted_as(post)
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
    filtered_words: &[String],
) -> CommandAnswer {
    let mut scores = scores(profile, &area.families);
    if scores.is_empty() {
        return nothing(profile, &area.name);
    }
    scores.sort_by_key(|score| Reverse(score.kills));
    let mut line = format!(
        "{} bestiary for {} ({}) k/d (kdr):",
        area.name,
        bold(&profile.player),
        profile.profile
    );
    let mut post = on_discord(&line);
    let mut left = scores.len();
    for score in &scores {
        let entry = score.entry();
        let longer = format!("{line} {} {entry}", pridge_name(&score.family.name));
        if !GameLine::fits_twice(&without_bold(&longer), filtered_words) {
            break;
        }
        line = longer;
        post.push('\n');
        post.push_str(&on_discord(&format!("{} {entry}", score.family.name)));
        left -= 1;
    }
    if left > 0 {
        let families = if left == 1 { "family" } else { "families" };
        post.push_str(&format!("\n-# {left} more {families} didn't fit"));
    }
    CommandAnswer::in_game(line).posted_as(post)
}

// Pridge reads only ASCII letters, digits, and spaces as the name of a family in an area.
fn pridge_name(name: &str) -> String {
    let name = name.replace(['\'', '’'], "");
    let words = name.split(|character: char| !character.is_ascii_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}
