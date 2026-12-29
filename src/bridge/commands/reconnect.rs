use std::time::{Duration, Instant};

use super::{Definition, Invocation, Level, Run};
use crate::bridge::cards::GREEN;
use crate::bridge::{Action, Card, CommandAnswer, Core};

pub const RECONNECT: Definition = Definition {
    name: "reconnect",
    aliases: &[],
    title: "Reconnect",
    description: "Start a new Minecraft session",
    category: None,
    game_help: None,
    level: Level::Admin,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(reconnect),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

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
    } else {
        ("The bridge is already reconnecting to Hypixel.", None)
    };
    let card = Card::titled(RECONNECT.title, text, GREEN);
    let mut actions = core.answer(invocation.requester, CommandAnswer::on_discord(card));
    actions.extend(start);
    actions
}
