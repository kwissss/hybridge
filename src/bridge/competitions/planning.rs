use std::collections::BTreeSet;
use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use crate::bridge::auto_ranks::DAY;
use crate::bridge::calendar::midnight_of;
use crate::bridge::cards::{RED, unix};
use crate::bridge::commands::skyblock::and_list;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::panel_pages::Area;
use crate::bridge::{Action, Core, HISTORY_KEPT, Key, Part, Press, SettingValue};

use super::cards::{GONE, closed, closed_card, day};
use super::{Competition, CompetitionChange, Stage};

// The page shows each open competition in full, so all of them have to fit in its message.
const MOST: usize = 5;

pub(super) fn days(first: SystemTime, last: SystemTime) -> String {
    format!("{} to {} UTC", day(first), day(last))
}

// The days, with the last one to sign up.
pub(super) fn all_days(first: SystemTime, last: SystemTime, until: Option<SystemTime>) -> String {
    let days = days(first, last);
    match until {
        Some(until) => format!("{days}, sign-ups until {}", day(until)),
        None => days,
    }
}

struct Plan {
    name: String,
    first: SystemTime,
    last: SystemTime,
    sign_up_until: Option<SystemTime>,
}

impl Core {
    pub(super) fn open_competitions(&self) -> impl Iterator<Item = &Competition> {
        (self.competitions.all.iter()).filter(|competition| competition.stage != Stage::Ended)
    }

    // The plan from the texts of the form, for a competition that has not started.
    fn plan(
        &self,
        of: Option<u64>,
        [name, first, last, until]: [&str; 4],
        wall: SystemTime,
    ) -> Result<Plan, String> {
        let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            return Err("Give the competition a name.".into());
        }
        let today = day(wall);
        let (first, last) = (self.day_of(first, wall)?, self.day_of(last, wall)?);
        if first + DAY <= wall {
            return Err(format!(
                "The first day has to be today or later. Today is {today} in UTC."
            ));
        }
        if last < first {
            return Err("The last day can't be before the first day.".into());
        }
        self.fits(of, first, last)?;
        let sign_up_until = self.sign_up_until(of, until, last, wall)?;
        Ok(Plan {
            name,
            first,
            last,
            sign_up_until,
        })
    }

    // A day in the past stays when the form still has it.
    fn sign_up_until(
        &self,
        of: Option<u64>,
        text: &str,
        last: SystemTime,
        wall: SystemTime,
    ) -> Result<Option<SystemTime>, String> {
        if text.trim().is_empty() {
            return Ok(None);
        }
        let until = self.day_of(text, wall)?;
        if until > last {
            return Err("The last day to sign up can't be after the last day.".into());
        }
        let old = of.and_then(|id| self.competitions.get(id)?.sign_up_until);
        if until + DAY <= wall && old != Some(until) {
            let today = day(wall);
            return Err(format!(
                "The last day to sign up has to be today or later. Today is {today} in UTC."
            ));
        }
        Ok(Some(until))
    }

    fn day_of(&self, text: &str, wall: SystemTime) -> Result<SystemTime, String> {
        midnight_of(text.trim()).ok_or_else(|| format!("Write each day like {}.", day(wall)))
    }

    // No two competitions share a day.
    fn fits(&self, of: Option<u64>, first: SystemTime, last: SystemTime) -> Result<(), String> {
        if last + DAY > first + HISTORY_KEPT {
            return Err("A competition can take at most 365 days.".into());
        }
        let other = (self.open_competitions())
            .filter(|other| Some(other.id) != of)
            .find(|other| first <= other.last && other.first <= last);
        match other {
            Some(other) => Err(format!(
                "These days overlap with {}, which takes {}.",
                OutsideText::from(&other.name),
                days(other.first, other.last)
            )),
            None => Ok(()),
        }
    }

    pub(super) fn plan_competition(
        &mut self,
        panel: NonZeroU64,
        press: &Press,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        if !self.settings.leaderboards() {
            return Err("Turn on the coleweight leaderboards under Chat › Commands first.".into());
        }
        if self.open_competitions().count() >= MOST {
            return Err(format!(
                "There are already {MOST} competitions. Cancel one first."
            ));
        }
        let wall = self.wall_time(now);
        let Plan {
            name,
            first,
            last,
            sign_up_until,
        } = self.plan(None, texts(press), wall)?;
        // The time of the plan. Two can come within a second.
        let newest = self.competitions.all.iter().map(|one| one.id + 1).max();
        let competition = Competition {
            id: unix(wall).max(newest.unwrap_or_default()),
            name,
            first,
            last,
            sign_up_until,
            first_set: wall,
            stage: Stage::Planned,
            sign_ups: BTreeSet::new(),
            removed_players: BTreeSet::new(),
            card: None,
            post_due: true,
            line_due: Some(wall),
            standings: Vec::new(),
            unread: 0,
        };
        let what = what(&competition.name);
        Ok(
            self.change_kept(panel, press, now, what, Area::Competitions, |core| {
                core.competitions.all.push(competition.clone());
                let part = Part::Competitions(CompetitionChange::Written(competition));
                Some(("none".into(), all_days(first, last, sign_up_until), part))
            }),
        )
    }

    // The form of a running competition has only the last day and the last one to sign up.
    pub(super) fn change_competition(
        &mut self,
        id: u64,
        panel: NonZeroU64,
        press: &Press,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        let wall = self.wall_time(now);
        let Some(competition) = self.competitions.get(id) else {
            return Err(GONE.into());
        };
        let shown = OutsideText::from(&competition.name);
        let new = match (competition.stage, &press.values[..]) {
            (Stage::Planned, [_, _, _, _]) => self.plan(Some(id), texts(press), wall)?,
            (Stage::Running, _) if !competition.open(wall) => {
                return Err(format!("{shown} is over. Its result comes within an hour."));
            }
            (Stage::Running, [last, until]) => {
                let last = self.day_of(last, wall)?;
                if last < competition.last {
                    return Err(format!(
                        "{shown} has started, so its last day can only move to a later one."
                    ));
                }
                self.fits(Some(id), competition.first, last)?;
                Plan {
                    name: competition.name.clone(),
                    first: competition.first,
                    last,
                    sign_up_until: self.sign_up_until(Some(id), until, last, wall)?,
                }
            }
            (Stage::Ended, _) => return Err(GONE.into()),
            _ => {
                return Err(format!(
                    "{shown} has started since you opened this form. Open it again."
                ));
            }
        };
        let old = competition;
        let same_days = (old.first, old.last) == (new.first, new.last);
        if old.name == new.name && same_days && old.sign_up_until == new.sign_up_until {
            return Ok(vec![]);
        }
        let mut texts = (
            all_days(old.first, old.last, old.sign_up_until),
            all_days(new.first, new.last, new.sign_up_until),
        );
        if old.name != new.name {
            let name = OutsideText::from(&new.name);
            texts = (
                format!("{shown}, {}", texts.0),
                format!("{name}, {}", texts.1),
            );
        }
        let what = what(&old.name);
        Ok(
            self.change_kept(panel, press, now, what, Area::Competitions, |core| {
                let Plan {
                    name,
                    first,
                    last,
                    sign_up_until,
                } = new;
                let written = core.competitions.write(id, |competition| {
                    competition.name = name;
                    if competition.first != first {
                        competition.first_set = wall;
                    }
                    competition.first = first;
                    competition.last = last;
                    competition.sign_up_until = sign_up_until;
                })?;
                Some((texts.0, texts.1, written))
            }),
        )
    }

    pub(super) fn cancel_competition(
        &mut self,
        id: u64,
        panel: NonZeroU64,
        press: &Press,
        now: Instant,
    ) -> Vec<Action> {
        let Some(competition) = (self.open_competitions()).find(|open| open.id == id) else {
            return vec![];
        };
        let before = days(competition.first, competition.last);
        let what = what(&competition.name);
        let mut cards = Vec::new();
        let mut actions = self.change_kept(panel, press, now, what, Area::Competitions, |core| {
            let part;
            (part, cards) = core.remove_competitions(vec![id]);
            Some((before, "cancelled".into(), part))
        });
        actions.extend(cards);
        actions
    }

    // Competitions need the leaderboards, so one that is off cancels them. A variable on the host
    // can turn it off too.
    pub(super) fn cancel_without_leaderboards(&mut self) -> Vec<Action> {
        let open: Vec<u64> = self.open_competitions().map(|open| open.id).collect();
        if open.is_empty() {
            return vec![];
        }
        let (part, cards) = self.remove_competitions(open);
        let mut actions = vec![Action::Save(part)];
        actions.extend(cards);
        actions
    }

    // The save, and the last edit of each card.
    fn remove_competitions(&mut self, ids: Vec<u64>) -> (Part, Vec<Action>) {
        let text = "This competition was cancelled.";
        let mut cards = Vec::new();
        let competitions = &mut self.competitions;
        for competition in (competitions.all).extract_if(.., |one| ids.contains(&one.id)) {
            let id = competition.id;
            competitions.shown.remove(&id);
            competitions.refused.remove(&id);
            if let Some(tag) = competitions.posting.remove(&id) {
                self.posts.ended(tag, closed_card(&competition, text, RED));
            }
            cards.extend((competition.card).map(|card| closed(&competition, card, text, RED)));
        }
        (Part::Competitions(CompetitionChange::Removed(ids)), cards)
    }

    // What a setting that turns off cancels, as a sentence for the question before it.
    pub(in crate::bridge) fn cancelled_by_turning_off(&self, key: Key) -> Option<String> {
        let settings = &self.settings;
        if !matches!(key, Key::Coleweight | Key::ColeweightLeaderboards)
            || settings.get(key) != SettingValue::Flag(true)
            || settings.locked(key).is_some()
            || !settings.leaderboards()
        {
            return None;
        }
        let names: Vec<String> = (self.open_competitions())
            .map(|open| OutsideText::from(&open.name).to_string())
            .collect();
        (!names.is_empty()).then(|| format!("This cancels {}.", and_list(&names)))
    }
}

fn texts(press: &Press) -> [&str; 4] {
    let text = |index: usize| press.values.get(index).map_or("", String::as_str);
    [text(0), text(1), text(2), text(3)]
}

pub(super) fn what(name: &str) -> String {
    format!("competition {}", OutsideText::from(name))
}
