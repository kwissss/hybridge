use std::time::{Duration, Instant};

use super::next_mayor::{NEXT_MAYOR, next_mayor_answer};
use super::{Category, Definition, Invocation, Level, Run};
use crate::bridge::answer_style::and_list;
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::cached::Cached;
use crate::bridge::fetches::{Fetch, unavailable};
use crate::bridge::mayor_heads::MayorHeads;
use crate::bridge::skyblock_election::{Election, Politician};
use crate::bridge::{Action, CommandAnswer, Core, Requester};

pub const MAYOR: Definition = Definition {
    category: Some(Category::SkyBlock),
    ..Definition::new(
        "mayor",
        "Mayor",
        "Show SkyBlock's mayor and minister with their perks",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Chat(mayor),
    )
};

// An answer of Hypixel counts for this long.
const FRESH: Duration = Duration::from_secs(300);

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

impl Default for Mayors {
    fn default() -> Self {
        Self {
            asked: Vec::new(),
            election: Cached::fresh_only(FRESH),
        }
    }
}

impl Mayors {
    pub(super) fn is_missing(&self, now: Instant) -> bool {
        self.election.state(now).is_missing()
    }

    // None while no answer counts.
    pub(super) fn election(&self, now: Instant) -> Option<&Election> {
        self.election.state(now).ready()
    }
}

fn mayor(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    asks(core, Question::Mayor, invocation, now)
}

pub(super) fn next_mayor(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    asks(core, Question::NextMayor, invocation, now)
}

fn asks(core: &mut Core, question: Question, invocation: Invocation, now: Instant) -> Vec<Action> {
    if !core.mayors.is_missing(now) {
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
        let Some(election) = self.mayors.election(now) else {
            let definition = match question {
                Question::Mayor => &MAYOR,
                Question::NextMayor => &NEXT_MAYOR,
            };
            return self.lookup_failure(definition, requester, unavailable(&Fetch::Election));
        };
        let answer = match question {
            Question::Mayor => CommandAnswer::in_game(game_line(election))
                .posted_as(post(election, &self.mayor_heads)),
            Question::NextMayor => next_mayor_answer(
                election,
                self.wall_time(now),
                self.settings.filtered_words(),
                &self.mayor_heads,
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

fn post(election: &Election, heads: &MayorHeads) -> String {
    let line = |office: &str, politician: &Politician| {
        let head = heads.before(&politician.name, " ");
        format!("{office} {head}{}", on_discord(&with_perks(politician)))
    };
    let mut text = line("Mayor", &election.mayor);
    if let Some(minister) = &election.minister {
        text += &format!("\n{}", line("Minister", minister));
    }
    text
}

fn with_perks(politician: &Politician) -> String {
    let name = bold(politician.name.plain());
    let perks = perk_list(politician);
    if perks.is_empty() {
        return name;
    }
    format!("{name} with {perks}")
}

pub(super) fn perk_list(politician: &Politician) -> String {
    let perks: Vec<&str> = (politician.perks.iter())
        .map(|perk| perk.name.plain())
        .collect();
    and_list(&perks)
}
