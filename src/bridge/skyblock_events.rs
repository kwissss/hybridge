use std::time::{Instant, SystemTime};

use super::answer_style::and_list;
use super::cards::{GREEN, alert, unix};
use super::discord_text::OutsideText;
use super::fetches::Fetch;
use super::head_emojis::HEAD_GAP;
use super::mayor_heads::MayorHeads;
use super::skyblock_calendar::{Festival, MayorVote, SkyBlockDay};
use super::skyblock_election::{Election, OpenElection, Perk, Politician};
use super::{Action, Card, Chat, Core};

#[derive(Default)]
pub(super) struct SkyBlockEvents {
    // Unknown until the first tick after a start, so a festival that began before the start
    // does not post.
    day: Option<SkyBlockDay>,
    // The start of a Fishing Festival that waits for the election data, which says whether it
    // takes place.
    fishing_festival_day: Option<SkyBlockDay>,
    // The year of the election that the latest known mayor won. Unknown until the first read
    // after a start or after the switch comes on, which only fills it.
    mayor_year: Option<u64>,
    // The year of the latest election that was open for voting, or 0 when none was open since
    // the first read. Unknown until that read, as for the mayor.
    election_year: Option<u64>,
}

impl Core {
    pub(super) fn skyblock_events_tick(&mut self, now: Instant) -> Vec<Action> {
        if !self.settings.new_mayor() {
            self.news.skyblock_events.mayor_year = None;
        }
        if !self.settings.election_opens() {
            self.news.skyblock_events.election_year = None;
        }
        let day = SkyBlockDay::at(self.wall_time(now));
        let before = self.news.skyblock_events.day.replace(day);
        if before.is_none_or(|before| before == day) {
            return vec![];
        }
        match day.festival() {
            Some(Festival::Fishing) if self.settings.fishing_festival() => {
                self.news.skyblock_events.fishing_festival_day = Some(day);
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
    pub(super) fn election_read(
        &mut self,
        election: Option<&Election>,
        now: Instant,
    ) -> Vec<Action> {
        let fishing = self.news.skyblock_events.fishing_festival_day.take();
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
        if self.settings.new_mayor()
            && is_later(&mut self.news.skyblock_events.mayor_year, election.year)
        {
            actions.extend(self.new_mayor(election));
        }
        if self.settings.election_opens() {
            let year = election.open.as_ref().map_or(0, |open| open.year);
            if is_later(&mut self.news.skyblock_events.election_year, year)
                && let Some(open) = &election.open
            {
                actions.extend(self.election_opened(open, now));
            }
        }
        actions
    }

    fn election_opened(&mut self, election: &OpenElection, now: Instant) -> Vec<Action> {
        let names: Vec<&str> = (election.candidates.iter())
            .map(|candidate| candidate.name.plain())
            .collect();
        let names = and_list(&names);
        let line = format!("Voting for the next mayor is open. The candidates are {names}.");
        let ends = MayorVote::open_end(self.wall_time(now));
        let card = voting_card(election, ends, &self.mayor_heads);
        self.post_skyblock_event(card, line)
    }

    fn new_mayor(&mut self, election: &Election) -> Vec<Action> {
        let mayor = &election.mayor;
        let mut line = format!("{} is the new mayor", mayor.name.plain());
        if !mayor.perks.is_empty() {
            line += &format!(" with {}", and_list(&perk_names(&mayor.perks)));
        }
        line += ".";
        if let Some(minister) = &election.minister {
            let perks = and_list(&perk_names(&minister.perks));
            line += &format!(" {} is the minister with {perks}.", minister.name.plain());
        }
        self.post_skyblock_event(mayor_card(election, &self.mayor_heads), line)
    }

    fn festival_started(&mut self, festival: Festival, day: SkyBlockDay) -> Vec<Action> {
        let name = festival.name();
        let end = unix(day.start() + Festival::LENGTH);
        self.post_skyblock_event(
            alert(
                format!(
                    "### {} {name} has started\nIt ends at <t:{end}:t>, <t:{end}:R>.",
                    festival.icon()
                ),
                GREEN,
            ),
            format!("The {name} has started. It lasts 1h."),
        )
    }

    fn post_skyblock_event(&mut self, card: Card, line: String) -> Vec<Action> {
        // Pridge shows a line with ": " as a Discord message.
        self.answer_in_game(Some(Chat::Guild), line.replace(": ", " - "));
        self.post_news(card)
    }
}

// Whether the year is after the latest known one, which it then becomes. An older year is an
// answer from a cache of Hypixel that is behind.
fn is_later(known: &mut Option<u64>, year: u64) -> bool {
    let before = *known;
    *known = before.max(Some(year));
    before.is_some_and(|before| before < year)
}

fn mayor_card(election: &Election, heads: &MayorHeads) -> Card {
    let section = |politician: &Politician, office: &str| {
        format!(
            "### {}{} is the {office}{}",
            heads.before(&politician.name, HEAD_GAP),
            politician.name,
            perk_lines(&politician.perks)
        )
    };
    let mut sections = vec![section(&election.mayor, "new mayor")];
    sections.extend((election.minister.iter()).map(|minister| section(minister, "minister")));
    Card::new(GREEN, None, sections, Vec::new())
}

// Without the end when the SkyBlock calendar has no open vote, because Hypixel's answer can be old.
fn voting_card(election: &OpenElection, ends: Option<SystemTime>, heads: &MayorHeads) -> Card {
    let mut sections = vec!["### The mayor election has started".to_string()];
    sections.extend(election.candidates.iter().map(|candidate| {
        format!(
            "{}**{}** · {}",
            heads.before(&candidate.name, HEAD_GAP),
            candidate.name,
            OutsideText::from(perk_names(&candidate.perks).join(", "))
        )
    }));
    sections.extend(
        ends.map(unix)
            .map(|ends| format!("-# Voting ends <t:{ends}:f>, <t:{ends}:R>")),
    );
    Card {
        spaced: true,
        ..Card::new(GREEN, None, sections, Vec::new())
    }
}

fn perk_names(perks: &[Perk]) -> Vec<&str> {
    perks.iter().map(|perk| perk.name.plain()).collect()
}

fn perk_lines(perks: &[Perk]) -> String {
    perks
        .iter()
        .map(|perk| format!("\n**{}** · {}", perk.name, perk.description))
        .collect()
}
