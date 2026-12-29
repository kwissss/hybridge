use std::time::Instant;

use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::bold::bold;
use crate::bridge::{Action, Core};

pub(super) const fn lookup(
    name: &'static str,
    aliases: &'static [&'static str],
    title: &'static str,
    description: &'static str,
    run: fn(&mut Core, Invocation, Instant) -> Vec<Action>,
) -> Definition {
    Definition {
        aliases,
        category: Some(Category::SkyBlock),
        arguments: &[OPTIONAL_PLAYER],
        ..Definition::new(
            name,
            title,
            description,
            Level::Everyone,
            CORRECTION_COOLDOWN,
            Run::Chat(run),
        )
    }
}

pub(super) fn listed(counts: &[(String, String)]) -> String {
    let items: Vec<String> = (counts.iter())
        .map(|(name, count)| format!("{name} {}", bold(count)))
        .collect();
    items.join(", ")
}
