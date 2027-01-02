use std::time::SystemTime;

use super::experience_days::ExperienceDays;
use super::queries::query;
use super::{Definition, GUILD_MEMBER, Level, Query, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::calendar::game_time;
use crate::bridge::cards::{GREEN, unix};
use crate::bridge::directory::valid_player_name;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::line_parser::skip_bracketed;
use crate::bridge::{Card, Core, Rank};

const LINE: &str = "g member";

pub const MEMBER: Definition = Definition {
    arguments: &[GUILD_MEMBER],
    run: Run::Query(Query {
        line: LINE,
        learn: None,
        facts: Some(member),
    }),
    ..query(
        "member",
        "Guild Member",
        "Show a guild member's rank, join date, and guild experience",
        Level::Everyone,
        LINE,
    )
};

fn member(core: &Core, lines: &[&str], _: SystemTime) -> Option<Card> {
    let [
        _guild,
        player,
        rank,
        joined,
        "Guild Exp Contributions:",
        days @ ..,
    ] = lines
    else {
        return None;
    };
    // "[MVP+] Steve", or the name alone.
    let name = skip_bracketed(player);
    if !valid_player_name(name) {
        return None;
    }
    let rank = Rank::from(rank.strip_prefix("Rank: ")?);
    let joined = unix(game_time(joined.strip_prefix("Joined: ")?)?);
    let days = ExperienceDays::read(days)?;
    let facts = [
        format!("**{}**", OutsideText::from(*player)),
        format!("**Guild rank** · {rank}"),
        format!("**Joined** · <t:{joined}:D>, <t:{joined}:R>"),
        format!(
            "**Guild experience** · {} in 7 days",
            thousands(days.week()?)
        ),
    ];
    Some(Card::in_depth(
        GREEN,
        core.uuid_of(name),
        vec![facts.join("\n"), days.section()],
        Vec::new(),
    ))
}
