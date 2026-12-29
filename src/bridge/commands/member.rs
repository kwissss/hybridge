use super::queries::query;
use super::{Definition, GUILD_MEMBER, Level};

pub const MEMBER: Definition = Definition {
    arguments: &[GUILD_MEMBER],
    ..query(
        "member",
        "Guild Member",
        "Show a guild member's rank, join date, and guild experience",
        Level::Everyone,
        "g member",
    )
};
