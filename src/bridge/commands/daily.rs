use std::time::Instant;

use super::chips::{NO_LINK, bold_count, chips_command, with_balance};
use super::fun::{answer, refused};
use super::{Definition, Invocation, Switch};
use crate::bridge::answer_style::{duration, thousands};
use crate::bridge::cards::GREEN;
use crate::bridge::{Action, Core, Key};

pub const DAILY: Definition = Definition {
    switch: Some(Switch {
        key: Key::DailyChips,
        is_on: |settings| settings.chips() && settings.daily_chips().is_some(),
    }),
    ..chips_command(
        "daily",
        &[],
        "Daily chips",
        "Get chips once a day, and more for each day in a row",
        &[],
        daily,
    )
};

fn daily(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    // The switch keeps the command off without an amount.
    let base = core.settings.daily_chips().unwrap_or_default();
    let Some(player) = core.player_of_caller(&invocation.caller) else {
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
    let did = format!(" got {}{streak}", bold_count(daily.chips));
    let rest = with_balance(&did, daily.balance);
    let mut actions = vec![daily.save];
    actions.extend(answer(core, invocation, rest, GREEN));
    actions
}
