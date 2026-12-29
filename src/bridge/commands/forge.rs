use std::ops::Range;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::forge_recipes::RECIPES;
use super::profile_lookups::lookup;
use super::skyblock::experience;
use super::{Definition, Invocation};
use crate::bridge::answer_style::duration;
use crate::bridge::bold::{bold, on_discord, without_bold};
use crate::bridge::cards::unix;
use crate::bridge::fetches::Fetch;
use crate::bridge::in_game::GameLine;
use crate::bridge::lookup_answers::{Lookup, MemberProfile};
use crate::bridge::skyblock_calendar::MayorVote;
use crate::bridge::skyblock_election::Election;
use crate::bridge::{Action, CommandAnswer, Core, Settings, item_names, mining_tree, skill_tree};

pub const FORGE: Definition = lookup(
    "forge",
    &[],
    "Forge",
    "Show what a player has in the Forge",
    forge,
);

#[derive(Default)]
pub(in crate::bridge) struct Forges {
    // The commands that wait for the election read in flight, which says if the Forge is faster.
    waiting: Vec<Invocation>,
}

fn forge(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    // Without an API key the election helps nobody.
    if core.settings.lookups() && core.mayors.is_missing(now) {
        core.forges.waiting.push(invocation);
        return core.fetch(Fetch::Election, now);
    }
    core.look_up_forge(invocation, now)
}

impl Core {
    // An election read ended, also a failed one.
    pub(in crate::bridge) fn forge_election_read(&mut self, now: Instant) -> Vec<Action> {
        std::mem::take(&mut self.forges.waiting)
            .into_iter()
            .flat_map(|invocation| self.look_up_forge(invocation, now))
            .collect()
    }

    fn look_up_forge(&mut self, invocation: Invocation, now: Instant) -> Vec<Action> {
        let term = self.mayors.election(now).and_then(Term::of);
        let lookup = Lookup::new(&FORGE, move |profile, settings, wall| {
            Ok(forge_answer(profile, term.as_ref(), settings, wall))
        });
        self.start_lookup(lookup, invocation, now)
    }
}

// The time in office of the mayor, whose perk Molten Forge counts only for an item that started
// while it was active.
struct Term {
    time: Range<SystemTime>,
    molten_forge: bool,
}

impl Term {
    fn of(election: &Election) -> Option<Self> {
        Some(Self {
            time: MayorVote::term(election.year),
            molten_forge: election.has_molten_forge()?,
        })
    }
}

enum State {
    Ready,
    // At the latest, when a perk that is not known can end it sooner.
    Until(SystemTime, bool),
    // The time that the item takes is not known.
    Since(SystemTime),
}

struct Item {
    name: String,
    state: State,
}

impl Item {
    fn of(process: &Value, member: &Value, term: Option<&Term>, wall: SystemTime) -> Option<Self> {
        let id = process["id"].as_str()?;
        let start = UNIX_EPOCH + Duration::from_millis(experience(&process["startTime"]));
        let Some((_, name, seconds)) = RECIPES.iter().find(|(known, ..)| *known == id) else {
            return Some(Self {
                name: item_names::from_id(id)?,
                state: State::Since(start),
            });
        };
        let old = mining_tree::is_old(member);
        let molten_forge = term
            .filter(|term| term.time.contains(&start))
            .map(|term| term.molten_forge);
        // In thousandths, so this is in milliseconds.
        let left = 1000
            - quick_forge(experience(
                &skill_tree::perks(member, "mining")["quick_forge"],
            ));
        let mut takes = Duration::from_millis(seconds * left);
        if molten_forge == Some(true) {
            takes = takes * 3 / 4;
        }
        let end = start + takes;
        let state = if end <= wall {
            State::Ready
        } else {
            State::Until(end, old || molten_forge.is_none())
        };
        Some(Self {
            name: (*name).into(),
            state,
        })
    }

    fn line(&self, wall: SystemTime) -> String {
        let name = &self.name;
        match self.state {
            State::Ready => format!("{name} {}", bold("ready")),
            State::Until(end, at_most) => {
                let most = if at_most { "at most " } else { "" };
                let left = duration(end.duration_since(wall).unwrap_or_default());
                format!("{name} in {most}{}", bold(left))
            }
            State::Since(start) => {
                let since = duration(wall.duration_since(start).unwrap_or_default());
                format!("{name} started {since} ago")
            }
        }
    }

    fn post(&self, wall: SystemTime) -> String {
        let name = &self.name;
        match self.state {
            State::Ready => on_discord(&self.line(wall)),
            State::Until(end, at_most) => {
                let latest = if at_most { " at the latest" } else { "" };
                format!(
                    "{} <t:{1}:R>, <t:{1}:t>{latest}",
                    on_discord(name),
                    unix(end)
                )
            }
            State::Since(start) => format!("{} started <t:{}:R>", on_discord(name), unix(start)),
        }
    }
}

// What Quick Forge takes off, in thousandths of the time.
fn quick_forge(level: u64) -> u64 {
    match level {
        0 => 0,
        1..20 => 100 + 5 * level,
        _ => 300,
    }
}

fn forge_answer(
    profile: &MemberProfile,
    term: Option<&Term>,
    settings: &Settings,
    wall: SystemTime,
) -> CommandAnswer {
    let (player, name) = (&profile.player, &profile.profile);
    let forge = &profile.member["forge"];
    if forge.is_null() {
        let none = format!("No Forge items found for {player} ({name}).");
        return CommandAnswer::in_game(none);
    }
    let slots = forge["forge_processes"]["forge_1"].as_object();
    let mut items: Vec<Item> = (slots.into_iter().flatten())
        .filter_map(|(_, process)| Item::of(process, &profile.member, term, wall))
        .collect();
    if items.is_empty() {
        return CommandAnswer::in_game(format!("{player} ({name}) has nothing in the Forge."));
    }
    items.sort_by_key(|item| match item.state {
        State::Ready => (0, wall),
        State::Until(end, _) => (1, end),
        State::Since(start) => (2, start),
    });
    let head = format!("{} ({name}) forge", bold(player));
    let lines: Vec<String> = items.iter().map(|item| item.line(wall)).collect();
    let line = |shown: usize| {
        let mut line = format!("{head}, {}", lines[..shown].join(", "));
        if shown < lines.len() {
            line.push_str(&format!(", and {} more", lines.len() - shown));
        }
        line
    };
    let fitting = (1..=lines.len())
        .rev()
        .map(line)
        .find(|line| GameLine::fits_twice(&without_bold(line), settings.filtered_words()))
        .unwrap_or_else(|| line(1));
    let posts: Vec<String> = items.iter().map(|item| item.post(wall)).collect();
    let post = format!("{}\n{}", on_discord(&head), posts.join("\n"));
    CommandAnswer::in_game(fitting).posted_as(post)
}
