use std::time::{Duration, Instant};

use super::logout::NO_ACCOUNT;
use super::{Definition, Invocation, Level, Run, failure_card};
use crate::bridge::cards::GREEN;
use crate::bridge::{Action, Card, CommandAnswer, Core};

pub const RECONNECT: Definition = Definition::new(
    "reconnect",
    "Reconnect",
    "Start a new Minecraft session",
    Level::Admin,
    Duration::from_secs(10),
    Run::Answer(reconnect),
);

// Admin commands exist only on Discord.
fn reconnect(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    // A reconnect concerns everyone, so the answer is public.
    let (text, start) = if core.connections.end_stop() {
        (
            "Starting a new Minecraft session.",
            Some(Action::StartMinecraft),
        )
    } else if core.connections.plan_reconnect() {
        ("Reconnecting to Hypixel.", Some(Action::ReconnectMinecraft))
    } else if core.bridge_account.login_link().is_some() {
        let card = failure_card(RECONNECT.title, NO_ACCOUNT);
        return core.answer(invocation.requester, CommandAnswer::on_discord(card));
    } else if core.connections.try_started() {
        ("Trying to connect to Hypixel now.", Some(Action::TryNow))
    } else {
        ("The bridge is already reconnecting to Hypixel.", None)
    };
    let card = Card::titled(RECONNECT.title, text, GREEN);
    let mut actions = core.answer(invocation.requester, CommandAnswer::on_discord(card));
    actions.extend(start);
    actions
}
