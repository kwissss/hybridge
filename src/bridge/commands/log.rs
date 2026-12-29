use super::queries::query;
use super::{Definition, Level};

pub const LOG: Definition = query(
    "log",
    "Guild Log",
    "Show the guild's audit log",
    Level::Officer,
    "g log",
);
