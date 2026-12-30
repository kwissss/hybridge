use std::time::Instant;

use super::chips::{NO_LINK, chips, count, owner};
use super::fun::{answered, refused};
use super::{Definition, Invocation};
use crate::bridge::answer_style::{duration, thousands};
use crate::bridge::bold::bold;
use crate::bridge::{Action, Core};

pub const DAILY: Definition = chips(
    "daily",
    &[],
    "Daily chips",
    "Get chips once a day, and more for each day in a row",
    &[],
    daily,
);

fn daily(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let Some(base) = core.settings.daily_chips() else {
        return refused(core, invocation, |_| ", daily chips are off.".into());
    };
    let Some(player) = owner(core, &invocation) else {
        return refused(core, invocation, |_| NO_LINK.into());
    };
    let daily = match core.claim_daily(player.uuid, base, now) {
        Ok(daily) => daily,
        Err(left) => {
            let hint = format!(", your next daily comes in {}.", duration(left));
            return refused(core, invocation, |_| hint.clone());
        }
    };
    let streak = match daily.streak {
        1 => String::new(),
        days => format!(" for day {} in a row", thousands(days.into())),
    };
    let rest = format!(
        " got {}{streak}, and now has {}.",
        bold(count(daily.chips)),
        thousands(daily.balance)
    );
    let mut actions = vec![daily.save];
    actions.extend(answered(core, invocation, &rest));
    actions
}
