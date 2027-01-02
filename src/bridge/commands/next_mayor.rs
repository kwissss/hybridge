use std::cmp::Reverse;
use std::time::{Duration, SystemTime};

use super::mayor::{next_mayor, perk_list};
use super::{Category, Definition, Level, Run};
use crate::bridge::CommandAnswer;
use crate::bridge::answer_style::{and_list, duration};
use crate::bridge::bold::{bold, on_discord, without_bold};
use crate::bridge::cards::unix;
use crate::bridge::head_emojis::HEAD_GAP;
use crate::bridge::in_game::GameLine;
use crate::bridge::mayor_heads::MayorHeads;
use crate::bridge::skyblock_calendar::MayorVote;
use crate::bridge::skyblock_election::{Election, Perk, Politician};

pub const NEXT_MAYOR: Definition = Definition {
    other_names: &["specialmayor", "specmayor", "election"],
    category: Some(Category::SkyBlock),
    ..Definition::new(
        "nextmayor",
        "Next mayor",
        "Show who may be SkyBlock's next mayor",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Chat(next_mayor),
    )
};

pub(super) fn next_mayor_answer(
    election: &Election,
    wall: SystemTime,
    filtered_words: &[String],
    heads: &MayorHeads,
) -> CommandAnswer {
    let vote = MayorVote::open_or_next(wall);
    let open_end = MayorVote::open_end(wall);
    // While a special candidate runs, the candidates show it.
    let special = (vote.next_special())
        .filter(|(special, _)| special.opens() > wall)
        .map(|(special, name)| {
            let mut told = Told::at(&format!("{name} is up for election"), special.opens(), wall);
            if election.open.is_none() {
                told.post
                    .insert_str(0, &heads.before(&name.into(), HEAD_GAP));
            }
            told
        });
    let told = match &election.open {
        None if open_end.is_some() => {
            Told::plain("Voting for the next mayor opens soon").then(&special)
        }
        None => Told::at("Voting for the next mayor opens", vote.opens(), wall).then(&special),
        Some(open) => {
            let standing = Standing::of(&open.candidates);
            let post = standing.post(open_end, heads);
            let lines = standing.lines();
            let with = |line: &String| {
                let told = match open_end {
                    Some(ends) => Told::at(&format!("{line}, voting ends"), ends, wall),
                    None => Told::plain(line),
                };
                let post = post.clone().unwrap_or(told.post);
                Told { post, ..told }.then(&special)
            };
            (lines.iter().map(with))
                .find(|told| GameLine::fits_twice(&without_bold(&told.line), filtered_words))
                .unwrap_or_else(|| with(&lines[lines.len() - 1]))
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

// The candidates by their votes, or as Hypixel lists them while they have none.
struct Standing<'a> {
    candidates: Vec<&'a Politician>,
    votes: u64,
    // The perk of the second candidate as the minister. A special candidate has no such perk, and
    // has no minister as the mayor.
    minister: Option<&'a Perk>,
}

impl<'a> Standing<'a> {
    fn of(candidates: &'a [Politician]) -> Self {
        let mut sorted: Vec<&Politician> = candidates.iter().collect();
        sorted.sort_by_key(|candidate| Reverse(candidate.votes));
        let as_minister = |place: usize| {
            sorted
                .get(place)?
                .perks
                .iter()
                .find(|perk| perk.as_minister)
        };
        Self {
            minister: as_minister(0).and_then(|_| as_minister(1)),
            votes: candidates.iter().map(|candidate| candidate.votes).sum(),
            candidates: sorted,
        }
    }

    fn percent(&self, candidate: &Politician) -> u64 {
        (candidate.votes * 100 + self.votes / 2) / self.votes
    }

    fn leads(&self) -> String {
        let leader = self.candidates[0];
        let name = bold(leader.name.plain());
        format!("{name} leads with {}%", self.percent(leader))
    }

    fn share(&self, candidate: &Politician) -> String {
        format!("{} {}%", candidate.name.plain(), self.percent(candidate))
    }

    // The lines for the game, from the longest one.
    fn lines(&self) -> Vec<String> {
        let count = self.candidates.len();
        if self.votes == 0 {
            let names: Vec<&str> = (self.candidates.iter())
                .map(|candidate| candidate.name.plain())
                .collect();
            return (1..=count)
                .rev()
                .map(|shown| format!("The candidates are {}", and_list(&names[..shown])))
                .collect();
        }
        (2..=count)
            .rev()
            .map(|shown| self.line(shown, true, true))
            .chain([
                self.line(2, true, false),
                self.line(2, false, false),
                self.line(1, false, false),
            ])
            .collect()
    }

    fn line(&self, shown: usize, with_perks: bool, with_minister: bool) -> String {
        let mut line = self.leads();
        let perks = perk_list(self.candidates[0]);
        if with_perks && !perks.is_empty() {
            line += &format!(" ({perks})");
        }
        for (place, candidate) in self.candidates.iter().enumerate().take(shown).skip(1) {
            line += &format!(", {}", self.share(candidate));
            if let Some(perk) = self.minister.filter(|_| with_minister && place == 1) {
                line += &format!(" (minister with {})", perk.name.plain());
            }
        }
        // Pridge shows a line with ": " as a Discord message.
        line.replace(": ", " - ")
    }

    // The text for the bridge channel, or None while nobody has votes.
    fn post(&self, ends: Option<SystemTime>, heads: &MayorHeads) -> Option<String> {
        if self.votes == 0 {
            return None;
        }
        let with_head = |candidate: &Politician, line: &str| {
            heads.before(&candidate.name, HEAD_GAP) + &on_discord(line)
        };
        let mut leads = self.leads();
        let perks = perk_list(self.candidates[0]);
        if !perks.is_empty() {
            leads += &format!(" and brings {perks}");
        }
        let mut lines = vec![with_head(self.candidates[0], &leads)];
        let mut others = &self.candidates[1..];
        if let Some(perk) = self.minister {
            let share = self.share(others[0]);
            let line = format!("{share}, would be minister with {}", perk.name.plain());
            lines.push(with_head(others[0], &line));
            others = &others[1..];
        }
        if !others.is_empty() {
            let shares: Vec<String> = others.iter().map(|other| self.share(other)).collect();
            lines.push(on_discord(&shares.join(", ")));
        }
        lines.extend(ends.map(|ends| format!("Voting ends <t:{}:R>", unix(ends))));
        Some(lines.join("\n"))
    }
}
