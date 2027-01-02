use std::collections::{BTreeSet, HashMap, HashSet};
use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::asking::Asking;
use super::auto_ranks::DAY;
use super::{Action, Card, Core, MessageRef, Part, PlayerUuid, PostTag};

use auto_links::JoinPress;

pub(super) mod answers;
pub(super) mod auto_links;
pub(super) mod cards;
pub(super) mod page;
mod planning;
mod removals;
mod standings;
mod upkeep;

// How long the bridge tries to read the members after a start or an end, and to say a line.
const HOUR: Duration = Duration::from_secs(3_600);

// How far a competition is. A cancelled one leaves nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Planned,
    Running,
    // It has its result.
    Ended,
}

impl Stage {
    pub const ALL: [Stage; 3] = [Stage::Planned, Stage::Running, Stage::Ended];

    // The word that the store keeps.
    pub fn name(self) -> &'static str {
        match self {
            Stage::Planned => "planned",
            Stage::Running => "running",
            Stage::Ended => "ended",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Competition {
    pub id: u64,
    pub name: String,
    // The starts of the first and the last day in UTC. The last day counts in full.
    pub first: SystemTime,
    pub last: SystemTime,
    // The start of the last day to sign up, which counts in full. None is the end.
    pub sign_up_until: Option<SystemTime>,
    // When an admin last set the first day.
    pub first_set: SystemTime,
    pub stage: Stage,
    // Those of removed players too, for when an admin lets them back.
    pub sign_ups: BTreeSet<PlayerUuid>,
    // The players whom an admin removed. They don't take part and can't sign up.
    pub removed_players: BTreeSet<PlayerUuid>,
    // The latest card with the buttons.
    pub card: Option<MessageRef>,
    // The post of the stage still has to go out.
    pub post_due: bool,
    // Since when the line of the stage has to go out, until it is out or an hour is over.
    pub line_due: Option<SystemTime>,
    // The result: what each member who signed up gained.
    pub standings: Vec<(PlayerUuid, f64)>,
    // The members in the result whose last read at the end failed, so an earlier one counts.
    pub unread: u32,
}

impl Competition {
    fn end(&self) -> SystemTime {
        self.last + DAY
    }

    fn open(&self, wall: SystemTime) -> bool {
        self.stage != Stage::Ended && wall < self.end()
    }

    // Who takes part.
    fn players(&self) -> impl Iterator<Item = &PlayerUuid> {
        self.sign_ups.difference(&self.removed_players)
    }

    // When sign-ups close before the end.
    fn sign_ups_close(&self) -> Option<SystemTime> {
        self.sign_up_until.map(|day| day + DAY)
    }

    fn takes_sign_ups(&self, wall: SystemTime) -> bool {
        self.open(wall) && self.sign_ups_close().is_none_or(|close| wall < close)
    }

    // One that is over waits for its result and says nothing about its start.
    fn tells(&self, wall: SystemTime) -> bool {
        self.stage == Stage::Ended || self.open(wall)
    }

    // A Pridge client takes a line with ": " for a Discord message, and a line can go on with a
    // space after the name.
    fn name_in_game(&self) -> String {
        let mut name = self.name.trim_end_matches([':', ' ']).to_string();
        while name.contains(":: ") {
            name = name.replace(":: ", ": ");
        }
        name.replace(": ", " - ")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompetitionChange {
    // One competition, whole.
    Written(Competition),
    Removed(Vec<u64>),
}

pub(super) struct Competitions {
    // The oldest first.
    all: Vec<Competition>,
    // The posts that Discord has not answered.
    posting: HashMap<u64, PostTag>,
    // The posts that Discord refused, which wait for new access or a restart.
    refused: HashSet<u64>,
    // The lines in the send queue.
    queued: HashSet<u64>,
    // What each card shows that can still get an edit.
    shown: HashMap<u64, Card>,
    // The posts of results in which a head can still be missing.
    results: Vec<(u64, MessageRef)>,
    join_presses: Asking<JoinPress>,
    // The members who undid an auto-link at a press on Join since the start.
    unlinked: HashSet<NonZeroU64>,
}

impl Competitions {
    pub(super) fn new(all: Vec<Competition>) -> Self {
        Self {
            all,
            posting: HashMap::new(),
            refused: HashSet::new(),
            queued: HashSet::new(),
            shown: HashMap::new(),
            results: Vec::new(),
            join_presses: Asking::default(),
            unlinked: HashSet::new(),
        }
    }

    // The posts that Discord refused get another try.
    pub(super) fn access_changed(&mut self) {
        self.refused.clear();
    }

    // The start or the end that every member's read is due for, in the hour after it.
    pub(super) fn boundary(&self, wall: SystemTime) -> Option<SystemTime> {
        (self.all.iter())
            .filter(|competition| competition.stage == Stage::Running)
            .flat_map(|competition| [competition.first, competition.end()])
            .filter(|at| *at <= wall && wall < *at + HOUR)
            .max()
    }

    // The first read that the running competition can count from.
    pub(super) fn reads_since(&self) -> Option<SystemTime> {
        (self.all.iter())
            .filter(|competition| competition.stage == Stage::Running)
            .map(|competition| competition.first - DAY)
            .min()
    }

    fn get(&self, id: u64) -> Option<&Competition> {
        self.all.iter().find(|competition| competition.id == id)
    }

    // Changes the competition, if it is still there, and saves it.
    fn change(&mut self, id: u64, change: impl FnOnce(&mut Competition)) -> Option<Action> {
        self.write(id, change).map(Action::Save)
    }

    fn write(&mut self, id: u64, change: impl FnOnce(&mut Competition)) -> Option<Part> {
        let competition = (self.all.iter_mut()).find(|competition| competition.id == id)?;
        change(competition);
        let written = CompetitionChange::Written(competition.clone());
        Some(Part::Competitions(written))
    }

    // The next stage gets a post and a line of its own.
    fn advance(
        &mut self,
        id: u64,
        stage: Stage,
        wall: SystemTime,
        change: impl FnOnce(&mut Competition),
    ) -> Option<Action> {
        self.refused.remove(&id);
        self.change(id, |competition| {
            competition.stage = stage;
            competition.post_due = true;
            competition.line_due = Some(wall);
            change(competition);
        })
    }
}

impl Core {
    // Before the tick of the rounds, which read the members at a start and at an end.
    pub(super) fn competitions_tick(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let mut actions: Vec<Action> = self.forget_old_results(wall).into_iter().collect();
        if !self.settings.leaderboards() {
            actions.extend(self.cancel_without_leaderboards());
            return actions;
        }
        actions.extend(self.start_competitions(wall));
        actions.extend(self.end_competitions(wall));
        actions.extend(self.post_competitions(wall));
        actions.extend(self.edit_competition_cards(wall));
        actions.extend(self.edit_results());
        actions.extend(self.say_competitions(wall));
        actions
    }

    fn start_competitions(&mut self, wall: SystemTime) -> Vec<Action> {
        let due: Vec<u64> = (self.competitions.all.iter())
            .filter(|competition| competition.stage == Stage::Planned && competition.first <= wall)
            .map(|competition| competition.id)
            .collect();
        let starts = (due.into_iter())
            .filter_map(|id| self.competitions.advance(id, Stage::Running, wall, |_| {}));
        starts.collect()
    }
}
