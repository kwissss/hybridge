use super::queries::query;
use super::{Definition, Level};

pub const QUEST: Definition = query(
    "quest",
    "Guild Quest",
    "Show the progress of this week's guild quest",
    Level::Everyone,
    "g quest",
);
