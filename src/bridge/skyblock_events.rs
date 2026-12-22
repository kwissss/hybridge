use std::time::Instant;

use super::cards::{GREEN, alert, unix};
use super::discord_text::OutsideText;
use super::fetch_queue::Fetch;
use super::skyblock_calendar::{Festival, SkyBlockDay};
use super::skyblock_election::{Election, OpenElection, Perk};
use super::{Action, Chat, Core};

#[derive(Default)]
pub(super) struct SkyBlockEvents {
    // Unknown until the first tick after a start, so a festival that began before the start
    // does not post.
    day: Option<SkyBlockDay>,
    // The start of a Fishing Festival that waits for the election data, which says whether it
    // takes place.
    fishing: Option<SkyBlockDay>,
    // The year of the election that the latest known mayor won. Unknown until the first read
    // after a start or after the switch comes on, which only fills it.
    mayor: Option<u64>,
    // The year of the latest election that was open for voting, or 0 when none was open since
    // the first read. Unknown until that read, as for the mayor.
    election: Option<u64>,
}

impl Core {
    pub(super) fn skyblock_events_tick(&mut self, now: Instant) -> Vec<Action> {
        if !self.settings.new_mayor() {
            self.news.events.mayor = None;
        }
        if !self.settings.election_opens() {
            self.news.events.election = None;
        }
        let day = SkyBlockDay::at(self.wall_time(now));
        let before = self.news.events.day.replace(day);
        if before.is_none_or(|before| before == day) {
            return vec![];
        }
        match day.festival() {
            Some(Festival::Fishing) if self.settings.fishing_festival() => {
                self.news.events.fishing = Some(day);
                self.fetch(Fetch::Election, now)
            }
            Some(festival @ Festival::Spooky) if self.settings.spooky_festival() => {
                self.festival_started(festival, day)
            }
            Some(festival @ Festival::SeasonOfJerry) if self.settings.season_of_jerry() => {
                self.festival_started(festival, day)
            }
            _ => vec![],
        }
    }

    // None after a failed read.
    pub(super) fn election_read(&mut self, election: Option<Election>) -> Vec<Action> {
        let fishing = self.news.events.fishing.take();
        let Some(election) = election else {
            return vec![];
        };
        let mut actions = Vec::new();
        if let Some(day) = fishing
            && self.settings.fishing_festival()
            && election.has_fishing_festival()
        {
            actions.extend(self.festival_started(Festival::Fishing, day));
        }
        if self.settings.new_mayor() && is_later(&mut self.news.events.mayor, election.year) {
            actions.extend(self.new_mayor(&election));
        }
        if self.settings.election_opens() {
            let year = election.open.as_ref().map_or(0, |open| open.year);
            if is_later(&mut self.news.events.election, year)
                && let Some(open) = &election.open
            {
                actions.extend(self.election_opened(open));
            }
        }
        actions
    }

    fn election_opened(&mut self, election: &OpenElection) -> Vec<Action> {
        let mut section = "### Voting for the next mayor is open".to_string();
        for candidate in &election.candidates {
            let perks: Vec<&str> = candidate.perks.iter().map(|perk| &*perk.name).collect();
            section += &format!(
                "\n**{}** · {}",
                OutsideText::from(candidate.name.as_str()),
                OutsideText::from(perks.join(", "))
            );
        }
        let names = listed(election.candidates.iter().map(|candidate| &*candidate.name));
        let line = format!("Voting for the next mayor is open. The candidates are {names}.");
        self.post_event(section, line)
    }

    fn new_mayor(&mut self, election: &Election) -> Vec<Action> {
        let mayor = &election.mayor;
        let mut section = format!(
            "### {} is the new mayor{}",
            OutsideText::from(mayor.name.as_str()),
            perk_lines(&mayor.perks),
        );
        let mut line = format!("{} is the new mayor", mayor.name);
        if !mayor.perks.is_empty() {
            line += &format!(
                " with {}",
                listed(mayor.perks.iter().map(|perk| &*perk.name))
            );
        }
        line += ".";
        if let Some(minister) = &election.minister {
            section += &format!(
                "\n### {} is the minister{}",
                OutsideText::from(minister.name.as_str()),
                perk_lines(&minister.perks),
            );
            let perks = listed(minister.perks.iter().map(|perk| &*perk.name));
            line += &format!(" {} is the minister with {perks}.", minister.name);
        }
        self.post_event(section, line)
    }

    fn festival_started(&mut self, festival: Festival, day: SkyBlockDay) -> Vec<Action> {
        let name = festival.name();
        let end = unix(day.start() + Festival::LENGTH);
        self.post_event(
            format!("### The {name} has started\nUntil <t:{end}:t>."),
            format!("The {name} has started. It lasts 1h."),
        )
    }

    fn post_event(&mut self, section: String, line: String) -> Vec<Action> {
        // Pridge shows a line with ": " as a Discord message.
        self.answer_in_game(Some(Chat::Guild), line.replace(": ", " - "));
        self.post_news(alert(section, GREEN))
    }
}

// Whether the year is after the latest known one, which it then becomes. An older year is an
// answer from a cache of Hypixel that is behind.
fn is_later(known: &mut Option<u64>, year: u64) -> bool {
    let before = *known;
    *known = before.max(Some(year));
    before.is_some_and(|before| before < year)
}

fn perk_lines(perks: &[Perk]) -> String {
    perks
        .iter()
        .map(|perk| {
            format!(
                "\n**{}** · {}",
                OutsideText::from(perk.name.as_str()),
                OutsideText::from(perk.description.as_str())
            )
        })
        .collect()
}

// "A", "A and B", or "A, B, and C".
fn listed<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    match names.as_slice() {
        [] => String::new(),
        [name] => (*name).into(),
        [first, second] => format!("{first} and {second}"),
        [names @ .., last] => format!("{}, and {last}", names.join(", ")),
    }
}
