use std::time::Instant;

use super::queries::query;
use super::top_today::top_today;
use super::{Argument, Definition, Invocation, Kind, Level, Query, Run};
use crate::bridge::{Action, Core};

const WEEK: &str = "week";
const LINE: &str = "g top";

// Only Hypixel's list of today comes from the game, so /top runs the query itself.
const TOP_TODAY: Definition = Definition {
    run: Run::Query(Query {
        line: LINE,
        learn: None,
        facts: Some(top_today),
    }),
    ..query(
        "top",
        "Top Members",
        "List the members with the most guild experience, today or in the last 7 days",
        Level::Everyone,
        LINE,
    )
};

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
