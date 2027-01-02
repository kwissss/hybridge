use std::time::{Duration, Instant};

use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::answer_style::{duration, plural};
use crate::bridge::cards::{GREEN, RED};
use crate::bridge::version_notice::VERSION;
use crate::bridge::{AccountState, Action, Card, CommandAnswer, Core};

const CONNECTED: &str = "connected";
const DISCONNECTED: &str = "disconnected";

pub const STATUS: Definition = Definition {
    category: Some(Category::Guild),
    ..Definition::new(
        "status",
        "Status",
        "Show if the bridge is connected to Hypixel and Discord",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Answer(status),
    )
};

fn status(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let hypixel = hypixel_state(core);
    let discord = match core.connections.discord() {
        true => CONNECTED,
        false => DISCONNECTED,
    };
    let uptime = now.duration_since(core.started.unwrap_or(now));
    let queued = core.send_queue.messages();
    let line = status_line(hypixel, discord, uptime, queued);
    let card = status_card(hypixel, discord, uptime, queued);
    core.answer(invocation.requester, CommandAnswer::new(line, card))
}

// The connection, and what keeps guild chat from working on it.
fn hypixel_state(core: &Core) -> &'static str {
    if !core.connections.minecraft() {
        return match core.connections.stopped() {
            Some(_) => "disconnected (stopped reconnecting)",
            None => DISCONNECTED,
        };
    }
    match core.bridge_account.state() {
        Some(AccountState::Muted) => "connected (muted)",
        Some(AccountState::OutsideGuild) => "connected (not in a guild)",
        Some(AccountState::Speaking) | None => CONNECTED,
    }
}

fn lines(queued: usize) -> String {
    plural(queued as u64, "line")
}

fn status_line(hypixel: &str, discord: &str, uptime: Duration, queued: usize) -> String {
    let mut line = format!(
        "Hypixel {hypixel}, Discord {discord}, up {}, version {VERSION}",
        duration(uptime)
    );
    // Without a period after the version, where it would read as a part of it.
    if queued > 0 {
        line.push_str(&format!(", {} waiting to send.", lines(queued)));
    }
    line
}

fn status_card(hypixel: &str, discord: &str, uptime: Duration, queued: usize) -> Card {
    let mut facts = vec![
        ("Hypixel", hypixel.to_string()),
        ("Discord", discord.to_string()),
        ("Uptime", duration(uptime)),
        ("Version", VERSION.to_string()),
    ];
    if queued > 0 {
        facts.push(("Waiting to send", lines(queued)));
    }
    let facts = (facts.into_iter()).map(|(name, value)| (name.to_string(), value));
    let working = [hypixel, discord] == [CONNECTED; 2];
    let color = if working { GREEN } else { RED };
    let heading = format!("### {}", STATUS.title);
    Card::new(color, None, vec![heading], Vec::new()).with_facts(facts.collect())
}
