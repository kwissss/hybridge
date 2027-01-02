use std::collections::BTreeSet;
use std::time::{Duration, SystemTime};

use crate::bridge::answer_style::{and_list, decimals, plural};
use crate::bridge::auto_ranks::DAY;
use crate::bridge::board_rows::{BoardRow, heads_of};
use crate::bridge::bold::{bold, on_discord, without_bold};
use crate::bridge::cards::GREEN;
use crate::bridge::coleweight_gains::Ranked;
use crate::bridge::coleweight_rounds::TRY_AGAIN;
use crate::bridge::full_standings::{Board, full_button};
use crate::bridge::held_posts::HeadWait;
use crate::bridge::in_game::GameLine;
use crate::bridge::{Action, Card, Core, PlayerUuid};

use super::cards::{OVER, closed, heading};
use super::planning::days;
use super::{Competition, HOUR, Stage};

// A round that starts later after midnight counts as a gain from the read before it. The first try
// after a failed round at midnight comes earlier than this, and the second one does not.
const START_READ: Duration = TRY_AGAIN.saturating_mul(2);
pub(super) const SHOWN_IN_GAME: usize = 5;
// A result has only the podium in its line too, because the note about unread members needs room.
const PODIUM: usize = 3;
// The rows on a card that everyone sees. The full standings open on a private one.
pub(super) const SHOWN: usize = 10;

fn with_gain(board: &[Ranked]) -> impl Iterator<Item = &Ranked> {
    board.iter().filter(|row| row.weight > 0.0)
}

fn place(row: &Ranked) -> String {
    match row.place {
        1 if row.weight > 0.0 => "🥇".into(),
        2 if row.weight > 0.0 => "🥈".into(),
        3 if row.weight > 0.0 => "🥉".into(),
        place => format!("#{place}"),
    }
}

impl Core {
    // Counts from the read at the start, or from the last good one in the day before it, or else
    // from the first one after it. A round right after midnight is the read at the start, unless
    // the plan of the day, or a move to that day, made it due.
    fn competition_gain(&self, competition: &Competition, uuid: PlayerUuid) -> f64 {
        let (first, end) = (competition.first, competition.end());
        let reads = (first - DAY)..end;
        let counts_from = if competition.first_set < first {
            first + START_READ
        } else {
            competition.first_set.min(first + START_READ)
        };
        let rounds = counts_from..=(end + HOUR);
        self.coleweight_gains.gain_between(uuid, rounds, reads)
    }

    // The members who signed up and are in the guild, as far as the bridge knows.
    fn competitors(&self, competition: &Competition) -> impl Iterator<Item = PlayerUuid> {
        (competition.players().copied()).filter(|uuid| !self.membership(*uuid).may_take_away())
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
    // member list, and for the guild data while the list has old names, because only members of the
    // guild are in it.
    pub(super) fn end_competitions(&mut self, wall: SystemTime) -> Vec<Action> {
        if !self.bridge_account.in_guild()
            || !self.member_list_known()
            || self.member_list_finding()
            || self.old_names_asked()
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

    pub(super) fn standing_row(&self, row: &Ranked) -> BoardRow {
        let name = self.shown_name(&row.uuid);
        BoardRow {
            place: place(row),
            player: Some(row.uuid),
            text: format!("**{name}** · {}", decimals(row.weight)),
        }
    }

    // The rows of the first members, of those with a gain.
    pub(super) fn podium(&self, board: &[Ranked]) -> Vec<BoardRow> {
        let first = with_gain(board).take(PODIUM);
        first.map(|row| self.standing_row(row)).collect()
    }

    // The first rows, and a count of the others, and the heads in them.
    pub(super) fn standing_rows(&self, board: &[Ranked]) -> (String, HeadWait) {
        let rows = board.iter().take(SHOWN).map(|row| self.standing_row(row));
        let rows: Vec<BoardRow> = rows.collect();
        let heads = heads_of(&rows);
        let rows = self.board_rows(&rows).into_iter();
        let more = board.len().saturating_sub(SHOWN);
        let more = (more > 0).then(|| format!("and {more} more."));
        let text = rows.chain(more).collect::<Vec<_>>().join("\n");
        (text, heads)
    }

    // The first ones as a line names them, such as "#1 Alex +20.25, #2 Bob +5.5". Empty while nobody
    // has a gain.
    pub(super) fn first_in_game(&self, board: &[Ranked], count: usize) -> String {
        let first: Vec<String> = with_gain(board)
            .take(count)
            .map(|row| {
                let name = self.shown_name(&row.uuid);
                let (place, gain) = (row.place, decimals(row.weight));
                format!("#{place} {} +{gain}", bold(name.plain()))
            })
            .collect();
        first.join(", ")
    }

    // The line for the game, and the text for the bridge channel, which has room for the whole note.
    // A line that does not fit loses its note first, and then its last members, but never the winner.
    pub(super) fn result_line(&self, competition: &Competition) -> (String, String) {
        let name = competition.name_in_game();
        let board = self.standings(competition);
        let (results, stop) = if with_gain(&board).next().is_none() {
            let nobody = format!("{name} is over. {}", no_gain(competition));
            (vec![nobody], "")
        } else {
            let first = |count| format!("{name} is over, {}", self.first_in_game(&board, count));
            ((1..=PODIUM).rev().map(first).collect(), ".")
        };
        let noted = unread_members(competition)
            .map(|unread| (&results[0], format!("{}{stop} {unread}.", results[0])));
        let words = self.settings.filtered_words();
        let shortest = &results[results.len() - 1];
        let (result, line) = (noted.into_iter())
            .chain(results.iter().map(|result| (result, result.clone())))
            .find(|(_, line)| GameLine::fits_twice(&without_bold(line), words))
            .unwrap_or_else(|| (shortest, shortest.clone()));
        let post = on_discord(result);
        match unread_note(competition) {
            Some(note) => (line, format!("{post}\n-# {note}")),
            None => (line, post),
        }
    }

    pub(super) fn result_card(&self, competition: &Competition) -> Card {
        let board = self.standings(competition);
        let first: Vec<PlayerUuid> = with_gain(&board)
            .take_while(|row| row.place == 1)
            .map(|row| row.uuid)
            .collect();
        let heading = heading(competition);
        let days = format!("{}.", days(competition.first, competition.last));
        let note = unread_note(competition).map(|note| format!("\n-# {note}"));
        let note = note.unwrap_or_default();
        if first.is_empty() {
            let sections = vec![
                format!("{heading}\n{}", no_gain(competition)),
                format!("-# {days}{note}"),
            ];
            return Card::new(GREEN, None, sections, Vec::new());
        }
        let winners = match first.len() {
            1..=PODIUM => {
                let names = first.iter().map(|uuid| self.shown_name(uuid).to_string());
                format!("**{}**", and_list(&names.collect::<Vec<_>>()))
            }
            count => format!("**{count} members**"),
        };
        let gain = decimals(board[0].weight);
        let podium = self.podium(&board);
        let next: Vec<BoardRow> = (board.iter().take(SHOWN).skip(podium.len()))
            .map(|row| self.standing_row(row))
            .collect();
        let small: Vec<String> = (self.board_rows(&next).iter())
            .map(|row| format!("-# {row}"))
            .collect();
        let won = format!("{heading}\n{winners} won with {gain} Coleweight.");
        let mut sections = vec![format!("{won}\n{}", self.board_rows(&podium).join("\n"))];
        if !small.is_empty() {
            sections.push(small.join("\n"));
        }
        let members = plural(board.len() as u64, "member");
        let total = decimals(board.iter().map(|row| row.weight).sum());
        let together = if board.len() == 1 { "" } else { " together" };
        sections.push(format!(
            "-# {days} {members} took part and gained {total}{together}.{note}"
        ));
        let winner = match first[..] {
            [winner] => Some(winner),
            _ => None,
        };
        let left_out = board.len().saturating_sub(SHOWN);
        let button = full_button(Board::Competition(competition.id), left_out);
        let rows: Vec<BoardRow> = podium.into_iter().chain(next).collect();
        Card {
            waits: Some(heads_of(&rows)),
            ..Card::in_depth(GREEN, winner, sections, button.into_iter().collect())
        }
    }
}

fn no_gain(competition: &Competition) -> &'static str {
    if competition.standings.is_empty() {
        "Nobody signed up."
    } else {
        "Nobody who signed up gained Coleweight."
    }
}

fn unread_members(competition: &Competition) -> Option<String> {
    let members = plural(competition.unread.into(), "member");
    (competition.unread > 0).then(|| format!("Hybridge couldn't read {members} at the end"))
}

fn unread_note(competition: &Competition) -> Option<String> {
    let reads = match competition.unread {
        1 => "their last good read counts",
        _ => "their last good reads count",
    };
    unread_members(competition).map(|unread| format!("{unread}, so {reads}."))
}
