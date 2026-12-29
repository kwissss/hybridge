use std::time::Instant;

use super::queries::query;
use super::{Argument, Definition, Invocation, Kind, Level, Run};
use crate::bridge::{Action, Core};

const WEEK: &str = "week";

// Only Hypixel's list of today comes from the game, so /top runs the query itself.
const TOP_TODAY: Definition = query(
    "top",
    "Top Members",
    "List the members with the most guild experience, today or in the last 7 days",
    Level::Everyone,
    "g top",
);

pub const TOP: Definition = Definition {
    arguments: &[Argument {
        name: "period",
        description: "week for the last 7 days. Empty for today",
        max_length: 5,
        required: false,
        kind: Kind::Choice(&["today", WEEK]),
    }],
    run: Run::Discord(top),
    ..TOP_TODAY
};

fn top(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if invocation.argument().as_deref() == Some(WEEK) {
        return core.start_top_week(invocation.requester, &invocation.caller, now);
    }
    core.start_query(&TOP_TODAY, None, invocation.requester)
}
