use super::queries::query;
use super::{Definition, Level, Query, Run};
use crate::bridge::guild_info::INFO_LINE;

pub const GUILD_INFO: Definition = Definition {
    run: Run::Query(Query {
        line: INFO_LINE,
        learn: Some(|core, lines| core.shown_guild.informed(lines)),
        facts: None,
    }),
    ..query(
        "guildinfo",
        "Guild Info",
        "Show the guild's level, experience, and members",
        Level::Everyone,
        INFO_LINE,
    )
};
