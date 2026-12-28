use std::time::{Duration, Instant};

use super::next_mayor::{NEXT_MAYOR, next_mayor_answer};
use super::skyblock::and_list;
use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::cached::{Cached, State};
use crate::bridge::fetch_queue::{Fetch, unavailable};
use crate::bridge::skyblock_election::{Election, Politician};
use crate::bridge::{Action, CommandAnswer, Core, Requester};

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
    run: Run::Chat(mayor),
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
    asked: Vec<(Question, Requester)>,
    election: Cached<Election>,
}

#[derive(Clone, Copy)]
enum Question {
    Mayor,
    NextMayor,
}

fn mayor(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    asks(core, Question::Mayor, invocation, now)
}

pub(super) fn next_mayor(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    asks(core, Question::NextMayor, invocation, now)
}

fn asks(core: &mut Core, question: Question, invocation: Invocation, now: Instant) -> Vec<Action> {
    if core.mayors.election.state(FRESH, now) != State::Missing {
        return core.election_answer(question, invocation.requester, now);
    }
    let (wait, requester) = invocation.requester.waits(false);
    core.mayors.asked.push((question, requester));
    let mut actions: Vec<Action> = wait.into_iter().collect();
    actions.extend(core.fetch(Fetch::Election, now));
    actions
}

impl Core {
    // An election read ended, for a command or for the news. None after a failed read.
    pub(in crate::bridge) fn mayor_read(
        &mut self,
        election: Option<Election>,
        now: Instant,
    ) -> Vec<Action> {
        self.mayors.election.store(election, now);
        std::mem::take(&mut self.mayors.asked)
            .into_iter()
            .flat_map(|(question, requester)| self.election_answer(question, requester, now))
            .collect()
    }

    fn election_answer(
        &mut self,
        question: Question,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let read = &self.mayors.election;
        let election = (read.value()).filter(|_| read.state(FRESH, now) == State::Ready);
        let Some(election) = election else {
            let definition = match question {
                Question::Mayor => &MAYOR,
                Question::NextMayor => &NEXT_MAYOR,
            };
            return self.lookup_failure(definition, requester, unavailable(&Fetch::Election));
        };
        let answer = match question {
            Question::Mayor => {
                CommandAnswer::in_game(game_line(election)).posted_as(post(election))
            }
            Question::NextMayor => next_mayor_answer(
                election,
                self.wall_time(now),
                self.settings.filtered_words(),
            ),
        };
        self.answer(requester, answer)
    }
}

fn game_line(election: &Election) -> String {
    let mut line = format!("Mayor {}", with_perks(&election.mayor));
    if let Some(minister) = &election.minister {
        line += &format!(", minister {}", with_perks(minister));
    }
    // Pridge shows a line with ": " as a Discord message.
    line.replace(": ", " - ") + "."
}

fn post(election: &Election) -> String {
    let mut text = format!("Mayor {}", with_perks(&election.mayor));
    if let Some(minister) = &election.minister {
        text += &format!("\nMinister {}", with_perks(minister));
    }
    on_discord(&text)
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
