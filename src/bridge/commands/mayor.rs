use std::time::{Duration, Instant};

use super::skyblock::and_list;
use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::bold::bold;
use crate::bridge::cached::{Cached, State};
use crate::bridge::cards::GREEN;
use crate::bridge::fetch_queue::{Fetch, unavailable};
use crate::bridge::skyblock_election::{Election, Politician};
use crate::bridge::skyblock_events::{mayor_section, voting_section};
use crate::bridge::{Action, Card, CommandAnswer, Core, Requester};

pub const MAYOR: Definition = Definition {
    name: "mayor",
    aliases: &[],
    title: "Mayor",
    description: "Show SkyBlock's mayor and minister with their perks",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Answer(mayor),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[MAYOR];

// An answer of Hypixel counts for this long.
const FRESH: Duration = Duration::from_secs(300);

#[derive(Default)]
pub(in crate::bridge) struct Mayors {
    // The members who wait for the election read in flight, which answers them all.
    asked: Vec<Requester>,
    election: Cached<Election>,
}

fn mayor(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if core.mayors.election.state(FRESH, now) != State::Missing {
        return core.mayor_answer(invocation.requester, now);
    }
    let (wait, requester) = invocation.requester.waits(false);
    core.mayors.asked.push(requester);
    let mut actions: Vec<Action> = wait.into_iter().collect();
    actions.extend(core.fetch(Fetch::Election, now));
    actions
}

impl Core {
    // An election read ended, for this command or for the news. None after a failed read.
    pub(in crate::bridge) fn mayor_read(
        &mut self,
        election: Option<Election>,
        now: Instant,
    ) -> Vec<Action> {
        self.mayors.election.store(election, now);
        std::mem::take(&mut self.mayors.asked)
            .into_iter()
            .flat_map(|requester| self.mayor_answer(requester, now))
            .collect()
    }

    fn mayor_answer(&mut self, requester: Requester, now: Instant) -> Vec<Action> {
        let election = &self.mayors.election;
        match election.value() {
            Some(answer) if election.state(FRESH, now) == State::Ready => {
                let answer = CommandAnswer::new(game_line(answer), card(answer));
                self.answer(requester, answer)
            }
            _ => self.lookup_failure(&MAYOR, requester, unavailable(&Fetch::Election)),
        }
    }
}

fn card(election: &Election) -> Card {
    let sections = std::iter::once(mayor_section(election, "the mayor"))
        .chain(election.open.as_ref().map(voting_section))
        .collect();
    Card::new(GREEN, None, sections, Vec::new())
}

fn game_line(election: &Election) -> String {
    let mut line = format!("Mayor {}", with_perks(&election.mayor));
    if let Some(minister) = &election.minister {
        line += &format!(", minister {}", with_perks(minister));
    }
    // Pridge shows a line with ": " as a Discord message.
    line.replace(": ", " - ") + "."
}

fn with_perks(politician: &Politician) -> String {
    let name = bold(politician.name.plain());
    let perks: Vec<String> = (politician.perks.iter())
        .map(|perk| perk.name.plain().into())
        .collect();
    if perks.is_empty() {
        return name;
    }
    format!("{name} with {}", and_list(&perks))
}
