use std::collections::BTreeSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::bridge::answer_style::{decimals, plural};
use crate::bridge::auto_ranks::DAY;
use crate::bridge::cards::GREEN;
use crate::bridge::coleweight_gains::Ranked;
use crate::bridge::coleweight_rounds::TRY_AGAIN;
use crate::bridge::commands::skyblock::and_list;
use crate::bridge::member_list::Membership;
use crate::bridge::{Action, Card, Core, PlayerUuid};

use super::cards::{OVER, closed, heading};
use super::planning::days;
use super::{Competition, HOUR, Stage};

// A round that starts later after midnight counts as a gain from the read before it. The first try
// after a failed round at midnight comes earlier than this, and the second one does not.
const START_READ: Duration = TRY_AGAIN.saturating_mul(2);
const FIRST_IN_GAME: usize = 3;
// Discord takes 4000 characters of text in a message. The rest holds the other sections.
const ROWS_LENGTH: usize = 3_600;

fn with_gain(board: &[Ranked]) -> impl Iterator<Item = &Ranked> {
    board.iter().filter(|row| row.weight > 0.0)
}

impl Core {
    // Counts from the read at the start, or from the last good one in the day before it, or else
    // from the first one after it. A round right after midnight is the read at the start, unless
    // the plan of the day made it due.
    fn competition_gain(&self, competition: &Competition, uuid: PlayerUuid) -> f64 {
        let (first, end) = (competition.first, competition.end());
        let reads = (first - DAY)..end;
        // The ID is the time of the plan.
        let planned = UNIX_EPOCH + Duration::from_secs(competition.id);
        let counts_from = if planned < first {
            first + START_READ
        } else {
            planned.min(first + START_READ)
        };
        let rounds = counts_from..=(end + HOUR);
        self.coleweight_gains.gain_between(uuid, rounds, reads)
    }

    // The members who signed up and are in the guild, as far as the bridge knows.
    fn competitors(&self, competition: &Competition) -> impl Iterator<Item = PlayerUuid> {
        (competition.sign_ups.iter().copied())
            .filter(|uuid| self.membership(*uuid) != Membership::Outside)
    }

    pub(super) fn standings(&self, competition: &Competition) -> Vec<Ranked> {
        if competition.stage == Stage::Ended {
            return self.ranked(competition.standings.iter().copied());
        }
        let gains = (self.competitors(competition))
            .map(|uuid| (uuid, self.competition_gain(competition, uuid)));
        self.ranked(gains)
    }

    fn unread(&self, competition: &Competition) -> impl Iterator<Item = PlayerUuid> {
        let end = competition.end();
        (self.competitors(competition)).filter(move |uuid| {
            let read = self.coleweight_gains.last_read(*uuid);
            read.is_none_or(|at| at < end)
        })
    }

    // The members without a good read since the end of a competition, in the hour after it.
    pub(in crate::bridge) fn unread_competitors(&self, wall: SystemTime) -> BTreeSet<PlayerUuid> {
        (self.competitions.all.iter())
            .filter(|competition| competition.stage == Stage::Running)
            .filter(|competition| competition.end() <= wall && wall < competition.end() + HOUR)
            .flat_map(|competition| self.unread(competition))
            .collect()
    }

    // The result comes with the last read, or an hour after the end without it. It waits for the
    // member list, because only members of the guild are in it.
    pub(super) fn end_competitions(&mut self, wall: SystemTime) -> Vec<Action> {
        if !self.bridge_account.in_guild()
            || !self.member_list_known()
            || self.member_list_finding()
            || self.coleweight_rounds.running()
        {
            return vec![];
        }
        let due = |competition: &&Competition| {
            competition.stage == Stage::Running
                && competition.end() <= wall
                && (competition.end() + HOUR <= wall || self.unread(competition).next().is_none())
        };
        let ended: Vec<u64> = (self.competitions.all.iter())
            .filter(due)
            .map(|competition| competition.id)
            .collect();
        let mut actions = Vec::new();
        for id in ended {
            let Some(competition) = self.competitions.get(id) else {
                continue;
            };
            let board = self.standings(competition).into_iter();
            let standings = board.map(|row| (row.uuid, row.weight)).collect();
            let unread = self.unread(competition).count() as u32;
            let mut old = None;
            actions.extend(
                self.competitions
                    .advance(id, Stage::Ended, wall, |competition| {
                        competition.standings = standings;
                        competition.unread = unread;
                        old = competition.card.take();
                    }),
            );
            let competition = self.competitions.get(id);
            actions.extend(
                competition
                    .zip(old)
                    .map(|(competition, message)| closed(competition, message, OVER, GREEN)),
            );
        }
        actions
    }

    // One row for each member, and a count of those that did not fit.
    pub(super) fn standing_rows(&self, board: &[Ranked], most: usize) -> String {
        let mut text = String::new();
        for (index, row) in board.iter().enumerate() {
            let place = match row.place {
                1 if row.weight > 0.0 => "🥇".into(),
                2 if row.weight > 0.0 => "🥈".into(),
                3 if row.weight > 0.0 => "🥉".into(),
                place => format!("#{place}"),
            };
            let name = self.shown_name(&row.uuid);
            let line = format!("{place} {name} · {}\n", decimals(row.weight));
            if index == most || text.chars().count() + line.chars().count() > ROWS_LENGTH {
                text.push_str(&format!("and {} more.", board.len() - index));
                break;
            }
            text.push_str(&line);
        }
        text.trim_end().into()
    }

    // The first ones as a line names them, such as "Alex with 20.25 and Bob with 5.5".
    pub(super) fn first_in_game(&self, board: &[Ranked]) -> Vec<String> {
        with_gain(board)
            .take(FIRST_IN_GAME)
            .map(|row| {
                let name = self.shown_name(&row.uuid);
                format!("{} with {}", name.plain(), decimals(row.weight))
            })
            .collect()
    }

    pub(super) fn result_line(&self, competition: &Competition) -> String {
        let name = competition.name_in_game();
        let first = self.first_in_game(&self.standings(competition));
        let result = match first.len() {
            0 => no_gain(competition).into(),
            1 => format!("The winner is {}.", first[0]),
            count => format!("The first {count} are {}.", and_list(&first)),
        };
        match unread_note(competition) {
            Some(note) => format!("{name} is over. {result} {note}"),
            None => format!("{name} is over. {result}"),
        }
    }

    pub(super) fn result_card(&self, competition: &Competition) -> Card {
        let board = self.standings(competition);
        let winners: Vec<String> = with_gain(&board)
            .take_while(|row| row.place == 1)
            .map(|row| self.shown_name(&row.uuid).to_string())
            .collect();
        let heading = heading(competition);
        let days = format!("{}.", days(competition.first, competition.last));
        let note = unread_note(competition).map(|note| format!("\n-# {note}"));
        let note = note.unwrap_or_default();
        let sections = match winners.len() {
            0 => vec![
                format!("{heading}\n{}", no_gain(competition)),
                format!("-# {days}{note}"),
            ],
            count => {
                let gain = decimals(board[0].weight);
                let winners = match count {
                    1..=FIRST_IN_GAME => format!("**{}**", and_list(&winners)),
                    count => format!("**{count} members**"),
                };
                let total = decimals(board.iter().map(|row| row.weight).sum());
                vec![
                    format!("{heading}\n{winners} won with {gain} coleweight."),
                    self.standing_rows(&board, board.len()),
                    format!("-# {days} Together they gained {total}.{note}"),
                ]
            }
        };
        Card::new(GREEN, None, sections, Vec::new())
    }
}

fn no_gain(competition: &Competition) -> &'static str {
    if competition.standings.is_empty() {
        "Nobody signed up."
    } else {
        "Nobody who signed up gained coleweight."
    }
}

fn unread_note(competition: &Competition) -> Option<String> {
    let reads = match competition.unread {
        0 => return None,
        1 => "their last good read counts",
        _ => "their last good reads count",
    };
    let members = plural(competition.unread.into(), "member");
    Some(format!(
        "Hybridge couldn't read {members} at the end, so {reads}."
    ))
}
