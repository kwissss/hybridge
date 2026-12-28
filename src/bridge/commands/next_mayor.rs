use std::cmp::Reverse;
use std::time::{Duration, SystemTime};

use super::mayor::next_mayor;
use super::skyblock::and_list;
use super::{Category, Definition, Level, Run};
use crate::bridge::CommandAnswer;
use crate::bridge::answer_style::{duration, thousands};
use crate::bridge::bold::{bold, on_discord, without_bold};
use crate::bridge::cards::unix;
use crate::bridge::in_game::GameLine;
use crate::bridge::skyblock_calendar::MayorVote;
use crate::bridge::skyblock_election::{Election, Politician};

pub const NEXT_MAYOR: Definition = Definition {
    name: "nextmayor",
    aliases: &[],
    title: "Next mayor",
    description: "Show who may be SkyBlock's next mayor",
    category: Some(Category::SkyBlock),
    game_help: None,
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[],
    run: Run::Chat(next_mayor),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[NEXT_MAYOR];

pub(super) fn next_mayor_answer(
    election: &Election,
    wall: SystemTime,
    filtered_words: &[String],
) -> CommandAnswer {
    let vote = MayorVote::open_or_next(wall);
    let is_open = vote.opens() <= wall;
    // While a special candidate runs, the candidates show it.
    let special = (vote.next_special())
        .filter(|(special, _)| special.opens() > wall)
        .map(|(special, name)| {
            Told::at(&format!("{name} is up for election"), special.opens(), wall)
        });
    let told = match &election.open {
        None if is_open => Told::plain("Voting for the next mayor opens soon").then(&special),
        None => Told::at("Voting for the next mayor opens", vote.opens(), wall).then(&special),
        Some(open) => {
            let with = |shown: usize| {
                let candidates = candidates(&open.candidates, shown);
                let told = match is_open {
                    true => Told::at(&format!("{candidates}, voting ends"), vote.ends(), wall),
                    false => Told::plain(&candidates),
                };
                told.then(&special)
            };
            (1..=open.candidates.len())
                .rev()
                .map(with)
                .find(|told| GameLine::fits_twice(&without_bold(&told.line), filtered_words))
                .unwrap_or_else(|| with(1))
        }
    };
    CommandAnswer::in_game(told.line).posted_as(told.post)
}

// What the game shows, and the same as Discord text for the bridge channel.
struct Told {
    line: String,
    post: String,
}

impl Told {
    fn plain(text: &str) -> Self {
        Self {
            line: format!("{text}."),
            post: format!("{}.", on_discord(text)),
        }
    }

    // The sentence ends with the time.
    fn at(text: &str, time: SystemTime, wall: SystemTime) -> Self {
        let left = time.duration_since(wall).unwrap_or_default();
        Self {
            line: format!("{text} in {}.", duration(left)),
            post: format!("{} <t:{}:R>.", on_discord(text), unix(time)),
        }
    }

    fn then(self, next: &Option<Self>) -> Self {
        let Some(next) = next else {
            return self;
        };
        Self {
            line: format!("{} {}", self.line, next.line),
            post: format!("{}\n{}", self.post, next.post),
        }
    }
}

// The first candidates by their votes, or as Hypixel lists them while they have none.
fn candidates(candidates: &[Politician], shown: usize) -> String {
    let mut sorted: Vec<&Politician> = candidates.iter().collect();
    sorted.sort_by_key(|candidate| Reverse(candidate.votes));
    let mut names = sorted.iter().take(shown);
    let all: u64 = candidates.iter().map(|candidate| candidate.votes).sum();
    if all == 0 {
        let names: Vec<String> = names.map(|one| one.name.plain().into()).collect();
        return format!("The candidates are {}", and_list(&names));
    }
    let Some(leader) = names.next() else {
        return String::new();
    };
    let percent = (leader.votes * 100 + all / 2) / all;
    let mut text = format!(
        "{} leads with {} votes ({percent}%)",
        bold(leader.name.plain()),
        thousands(leader.votes)
    );
    for candidate in names {
        text += &format!(
            ", {} {}",
            candidate.name.plain(),
            thousands(candidate.votes)
        );
    }
    text
}
