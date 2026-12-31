use super::Definition;
use super::accessory_power::accessory_power;
use super::catacombs::{class_levels, shown_catacombs_level};
use super::hotm::hotm_level;
use super::level::{skyblock_experience, skyblock_level};
use super::profile_lookups::lookup;
use super::skills::{skill_experience, skill_levels};
use super::skyblock::{Answer, api_off, average_level};
use super::slayer::slayer_levels;
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};

pub const PROFILE_LINE: Definition = lookup(
    "sb",
    &["stats"],
    "SkyBlock Profile",
    "Show a player's main levels in one line",
    |core, invocation, now| {
        core.start_lookup(Lookup::line(&PROFILE_LINE, profile_line), invocation, now)
    },
);

// Hypixel leaves out what an API hides and what the player never started. The line leaves out both.
fn profile_line(profile: &MemberProfile) -> Answer {
    let member = &profile.member;
    let (player, name) = (&profile.player, &profile.profile);
    let mut parts = Vec::new();
    if skyblock_experience(member).is_some() {
        let level = bold(thousands(skyblock_level(member)));
        parts.push(format!("SkyBlock level {level}"));
    }
    if let Some(all) = skill_experience(member) {
        let average = average_level(&skill_levels(member, all));
        parts.push(format!("skill average {}", bold(format!("{average:.1}"))));
    }
    if let Some(level) = shown_catacombs_level(member) {
        let average = average_level(&class_levels(member));
        parts.push(format!("Catacombs {}", bold(level)));
        parts.push(format!("class average {}", bold(format!("{average:.1}"))));
    }
    if member["slayer"]["slayer_bosses"].is_object() {
        let levels: Vec<String> = (slayer_levels(member).iter())
            .map(|(_, level)| level.to_string())
            .collect();
        parts.push(format!("slayers {}", bold(levels.join("/"))));
    }
    let power = accessory_power(member);
    if power > 0 {
        parts.push(format!("{} Accessory Power", bold(thousands(power))));
    }
    if let Some(level) = hotm_level(member) {
        parts.push(format!("HotM {}", bold(level)));
    }
    if parts.is_empty() {
        return Err(api_off("Skills", player, name));
    }
    Ok(format!("{} ({name}) {}", bold(player), parts.join(", ")))
}
