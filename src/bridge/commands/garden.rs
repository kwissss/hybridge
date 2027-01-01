use std::time::Instant;

use super::profile_lookups::lookup;
use super::skyblock::{experience, kinds, level_of, with_overflow};
use super::{Argument, Definition, Invocation, Kind, OPTIONAL_PLAYER};
use crate::bridge::answer_style::{noun, thousands};
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::lookup_answers::Lookup;
use crate::bridge::other_counts::{OtherCount, ProfileCount};
use crate::bridge::player_api::Garden;
use crate::bridge::{Action, Core};

pub const GARDEN: Definition = Definition {
    arguments: &[
        OPTIONAL_PLAYER,
        Argument {
            name: "crop",
            description: "One crop, such as wheat",
            max_length: 100,
            required: false,
            kind: Kind::Rest,
        },
    ],
    ..lookup(
        "garden",
        &["visitors"],
        "Garden",
        "Show a player's Garden level and visitors, or the harvest of one crop",
        garden,
    )
};

pub(in crate::bridge) struct Crop {
    pub(super) id: &'static str,
    name: &'static str,
    // The start of what a member types for it, without spaces.
    typed: &'static [&'static str],
}

const fn crop(id: &'static str, name: &'static str, typed: &'static [&'static str]) -> Crop {
    Crop { id, name, typed }
}

pub(super) static CROPS: [Crop; 13] = [
    crop("WHEAT", "Wheat", &["wheat"]),
    crop("CARROT_ITEM", "Carrot", &["carrot"]),
    crop("POTATO_ITEM", "Potato", &["potato"]),
    crop("PUMPKIN", "Pumpkin", &["pumpkin"]),
    crop("MELON", "Melon", &["melon"]),
    crop("SUGAR_CANE", "Sugar Cane", &["sugar", "cane"]),
    crop("CACTUS", "Cactus", &["cactus", "cacti"]),
    crop("INK_SACK:3", "Cocoa Beans", &["cocoa"]),
    crop("MUSHROOM_COLLECTION", "Mushroom", &["mushroom"]),
    crop("NETHER_STALK", "Nether Wart", &["netherwart", "wart"]),
    crop("DOUBLE_PLANT", "Sunflower", &["sunflower"]),
    crop("MOONFLOWER", "Moonflower", &["moonflower"]),
    crop("WILD_ROSE", "Wild Rose", &["wildrose", "rose"]),
];

// None for a text that names no crop, such as one against Hypixel's repeat filter.
fn typed_crop(text: &str) -> Option<&'static Crop> {
    let letters: String = (text.chars().filter(char::is_ascii_alphabetic))
        .map(|letter| letter.to_ascii_lowercase())
        .collect();
    let starts = |crop: &&Crop| crop.typed.iter().any(|typed| letters.starts_with(typed));
    CROPS.iter().find(starts)
}

// The total XP for the levels 2 to 15, from the wiki page The Garden/Leveling Rewards.
const LEVEL_XP: [u64; 14] = [
    70, 140, 280, 520, 1_120, 2_620, 4_620, 7_120, 10_120, 20_120, 30_120, 40_120, 50_120, 60_120,
];
const LAST_LEVEL: u64 = LEVEL_XP.len() as u64 + 1;
// The game stops at that level. Each level above it costs as much as each of the last five.
const XP_ABOVE: u64 = 10_000;

fn garden(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let crop = (invocation.arguments.get(1)).and_then(|typed| typed_crop(typed));
    let lookup = Lookup::of_profile_count(&GARDEN, move |player, profile| {
        let number = move |garden: &Option<Garden>| shown_total(garden.as_ref()?, crop);
        ProfileCount::Garden(OtherCount::new(number, move |garden| {
            let garden = garden.clone();
            move |total| {
                let garden = garden.as_ref();
                Ok(garden_answer(&player, &profile, garden, crop, total))
            }
        }))
    });
    core.start_lookup(lookup, invocation, now)
}

fn level(xp: u64) -> u64 {
    let above = xp.saturating_sub(LEVEL_XP[LEVEL_XP.len() - 1]) / XP_ABOVE;
    1 + level_of(xp, &LEVEL_XP) as u64 + above
}

// The harvest of the crop, or the visitors without one. Hypixel leaves out a crop that nobody
// harvested.
fn shown_total(garden: &Garden, crop: Option<&Crop>) -> Option<u64> {
    match crop {
        Some(crop) => kinds(&garden.harvested, [crop.id])[0],
        None => garden.visitors,
    }
}

fn garden_answer(
    player: &str,
    profile: &str,
    garden: Option<&Garden>,
    crop: Option<&'static Crop>,
    total: Count,
) -> String {
    let Some(garden) = garden else {
        return format!("{player} ({profile}) has no Garden.");
    };
    if let Some(crop) = crop {
        return crop_answer(player, profile, garden, crop, total);
    }
    let level = level(garden.experience);
    format!(
        "{} ({profile}) Garden level {}{}, {} {} served, {} unique {}",
        bold(player),
        bold(level.min(LAST_LEVEL)),
        with_overflow(level, LAST_LEVEL),
        total.bold(),
        noun(total.number, "visitor", "visitors"),
        bold(thousands(garden.unique_visitors)),
        noun(garden.unique_visitors, "visitor", "visitors"),
    )
}

fn crop_answer(
    player: &str,
    profile: &str,
    garden: &Garden,
    crop: &Crop,
    harvested: Count,
) -> String {
    let name = crop.name;
    if harvested.number == 0 {
        return format!("{player} ({profile}) has harvested no {name} in the Garden.");
    }
    let mut line = format!(
        "{} ({profile}) harvested {} {name} in the Garden",
        bold(player),
        harvested.bold_short()
    );
    let upgrade = experience(&garden.crop_upgrades[crop.id]);
    if upgrade > 0 {
        line.push_str(&format!(", crop upgrade {}", bold(upgrade)));
    }
    line + "."
}
