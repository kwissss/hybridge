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
        name,
        aliases,
        title,
        description,
        category: Some(Category::SkyBlock),
        game_help: None,
        level: Level::Everyone,
        cooldown: CORRECTION_COOLDOWN,
        arguments: &[OPTIONAL_PLAYER],
        run: Run::Chat(run),
        limit: None,
        approval: None,
        link_hint: false,
        always_in_game: false,
        grantable: false,
        prefix_names: &[],
        second_words: &[],
        switch: None,
    }
}

pub(super) fn listed(counts: &[(String, String)]) -> String {
    let items: Vec<String> = (counts.iter())
        .map(|(name, count)| format!("{name} {}", bold(count)))
        .collect();
    items.join(", ")
}
