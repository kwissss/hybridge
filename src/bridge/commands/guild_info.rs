use std::time::SystemTime;

use super::experience_days::ExperienceDays;
use super::queries::{number, query};
use super::{Definition, Level, Query, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::calendar::game_time;
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_info::INFO_LINE;
use crate::bridge::{Card, Core};

pub const GUILD_INFO: Definition = Definition {
    run: Run::Query(Query {
        line: INFO_LINE,
        learn: Some(|core, lines| core.shown_guild.informed(lines)),
        facts: Some(guild_info),
    }),
    ..query(
        "guildinfo",
        "Guild Info",
        "Show the guild's level, experience, and members",
        Level::Everyone,
        INFO_LINE,
    )
};

fn guild_info(_: &Core, lines: &[&str], _: SystemTime) -> Option<Card> {
    let [name, created, members, description, rest @ ..] = lines else {
        return None;
    };
    // The line about the last edit of the MOTD is no fact of the card.
    let rest = match rest {
        [motd, rest @ ..] if motd.starts_with("MOTD last edited") => rest,
        _ => rest,
    };
    let [experience, level, days @ ..] = rest else {
        return None;
    };
    let mut about = format!("**{}**", OutsideText::from(*name));
    let description = description.strip_prefix("Description: ")?;
    if description != "not set" {
        about.push_str(&format!("\n{}", OutsideText::from(description)));
    }
    let created = unix(game_time(created.strip_prefix("Created: ")?)?);
    let experience = number(experience.strip_prefix("Guild Exp: ")?)?;
    let facts = [
        format!("**Level** · {}", level_reached(level)?),
        format!("**Members** · {}", member_count(members)?),
        format!("**Created** · <t:{created}:D>"),
        format!("**Guild experience** · {}", thousands(experience)),
    ];
    let days = ExperienceDays::read(days)?.section();
    Some(Card::new(
        GREEN,
        None,
        vec![about, facts.join("\n"), days],
        Vec::new(),
    ))
}

// "Guild Level: 54 (47% to Level 55)"
fn level_reached(line: &str) -> Option<String> {
    let (level, rest) = line.strip_prefix("Guild Level: ")?.split_once(" (")?;
    let (percent, next) = rest.strip_suffix(')')?.split_once("% to Level ")?;
    let (level, percent, next) = (number(level)?, number(percent)?, number(next)?);
    Some(format!("{level} ({percent}% to Level {next})"))
}

// "Members: 56/125"
fn member_count(line: &str) -> Option<String> {
    let (members, limit) = line.strip_prefix("Members: ")?.split_once('/')?;
    Some(format!("{}/{}", number(members)?, number(limit)?))
}
