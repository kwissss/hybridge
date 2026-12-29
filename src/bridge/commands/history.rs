use super::queries::query;
use super::{Definition, Level};

pub const HISTORY: Definition = query(
    "history",
    "Guild History",
    "Show the guild history of the last 24 hours",
    Level::Officer,
    "g history",
);
