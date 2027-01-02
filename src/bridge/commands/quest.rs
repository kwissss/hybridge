use std::time::SystemTime;

use super::experience_days::number;
use super::queries::query;
use super::{Definition, Level, Query, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::{Card, Core, durations};

const LINE: &str = "g quest";

pub const QUEST: Definition = Definition {
    run: Run::Query(Query {
        line: LINE,
        learn: None,
        facts: Some(quest),
    }),
    ..query(
        "quest",
        "Guild Quest",
        "Show the progress of this week's guild quest",
        Level::Everyone,
        LINE,
    )
};

fn quest(_: &Core, lines: &[&str], now: SystemTime) -> Option<Card> {
    let [
        "Guild Quest Progress",
        "To complete the quest, Guild Members need to complete Challenges in any game.",
        tiers @ ..,
        reward,
        resets,
    ] = lines
    else {
        return None;
    };
    // Hypixel lists all four tiers, so a list with fewer misses a line.
    if tiers.len() != 4 {
        return None;
    }
    let tiers: Option<Vec<String>> = (1..)
        .zip(tiers)
        .map(|(tier, line)| {
            let (done, needed) = line
                .strip_prefix(&format!("Tier {tier}: "))?
                .split_once('/')?;
            let (done, needed) = (thousands(number(done)?), thousands(number(needed)?));
            Some(format!("**Tier {tier}** · {done} of {needed}"))
        })
        .collect();
    let reward = reward
        .strip_prefix("Reward: ")?
        .strip_suffix(" Guild Experience for each tier")?;
    // "1 days, 0 hours, 54 minutes"
    let left = durations::parse(&resets.strip_prefix("Resets in: ")?.replace(',', ""))?;
    Some(Card::new(
        GREEN,
        None,
        vec![
            "### Guild quest\nGuild members complete challenges in any game.".into(),
            tiers?.join("\n"),
            format!(
                "-# Each tier gives {} guild experience · Resets <t:{}:R>",
                thousands(number(reward)?),
                unix(now.checked_add(left)?)
            ),
        ],
        Vec::new(),
    ))
}
