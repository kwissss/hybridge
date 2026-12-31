use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use super::auto_ranks::DAY;
use super::coleweight::Reading;
use super::coleweight_gains::{GoodRead, Reads};
use super::fetches::Fetch;
use super::{Action, ColeweightChange, Core, Part, PlayerUuid, Settings};

// A round that got no first cost table comes again after this long, instead of a day.
const ROUND_AGAIN: Duration = Duration::from_secs(3600);
// Between two tries to read the members at the start or the end of a competition.
pub(super) const TRY_AGAIN: Duration = Duration::from_secs(600);

// One read of every member, which the leaderboards and automatic ranks share. The cost table before
// and after the reads shows whether the service counted all of them the same way.
struct Round {
    start: SystemTime,
    // A round after a competition reads only these members again.
    only: Option<HashSet<PlayerUuid>>,
    // None until the first cost table came.
    costs: Option<String>,
    // The reads that got an answer, with their times.
    reads: HashMap<PlayerUuid, (SystemTime, Reading)>,
    // Every member is read, and the second cost table is on the way.
    read_all: bool,
}

pub(super) struct ColeweightRounds {
    last_start: Option<SystemTime>,
    // The start of the last round since the bridge started.
    tried: Option<SystemTime>,
    running: Option<Round>,
}

impl ColeweightRounds {
    pub(super) fn new(last_start: Option<SystemTime>) -> Self {
        Self {
            last_start,
            tried: None,
            running: None,
        }
    }

    fn daily_due(&self, wall: SystemTime) -> bool {
        (self.last_start).is_none_or(|at| wall.duration_since(at).unwrap_or_default() >= DAY)
    }

    fn can_try(&self, wall: SystemTime) -> bool {
        (self.tried).is_none_or(|at| wall.duration_since(at).unwrap_or_default() >= TRY_AGAIN)
    }

    fn save_start(&self) -> Action {
        Action::Save(Part::Coleweight(ColeweightChange::Started(self.last_start)))
    }

    pub(super) fn running(&self) -> bool {
        self.running.is_some()
    }

    // The start of the round that is on, if one is.
    pub(super) fn since(&self) -> Option<SystemTime> {
        self.running.as_ref().map(|round| round.start)
    }

    pub(super) fn read(&mut self, uuid: PlayerUuid, at: SystemTime, reading: &Reading) {
        if let Some(round) = &mut self.running {
            round.reads.insert(uuid, (at, reading.clone()));
        }
    }
}

impl Settings {
    pub(super) fn leaderboards(&self) -> bool {
        self.coleweight() && self.coleweight_leaderboards()
    }
}

// The whole document as text, to compare it with another one. The service sends its errors with
// status 200 too, and those are no list of costs. It gives some costs as text.
fn cost_table(body: &str) -> Option<String> {
    let table: Value = serde_json::from_str(body).ok()?;
    let rows = table.as_array().filter(|rows| !rows.is_empty())?;
    let costs = |row: &Value| match &row["cost"] {
        Value::String(cost) => cost.parse::<f64>().is_ok_and(f64::is_finite),
        cost => cost.is_number(),
    };
    rows.iter().all(costs).then(|| table.to_string())
}

impl Core {
    // Before the tick of automatic ranks, whose run takes the places of a round that is on. If both
    // were due on one tick and the run came first, it would read a member whom the round reads again.
    pub(super) fn coleweight_round_tick(&mut self, now: Instant) -> Vec<Action> {
        if !self.settings.leaderboards() {
            self.coleweight_rounds.running = None;
            return vec![];
        }
        let Some(round) = &self.coleweight_rounds.running else {
            return self.start_round(now);
        };
        if round.costs.is_none() || round.read_all {
            return vec![];
        }
        let missing: Vec<PlayerUuid> = (self.members_to_read())
            .filter(|uuid| round.only.as_ref().is_none_or(|only| only.contains(uuid)))
            .filter(|uuid| !round.reads.contains_key(uuid))
            .filter(|uuid| !self.global_places.failed(*uuid))
            .collect();
        if !missing.is_empty() {
            return self.read_place(&missing, now);
        }
        // A listed member whose name still waits for its UUID needs a read too.
        if self.member_list_finding() {
            return vec![];
        }
        if let Some(ends) = self.fetches.coleweight_throttled(now) {
            if self.global_places.waits_too_long(ends, now) {
                self.coleweight_rounds.running = None;
                return vec![self.global_places.save()];
            }
            return vec![];
        }
        if let Some(round) = &mut self.coleweight_rounds.running {
            round.read_all = true;
        }
        // Never refused, because the pause is over.
        self.fetch_unless_paused(Fetch::ColeweightCosts, now)
            .unwrap_or_default()
    }

    // Whether the daily round is due now or within this time.
    pub(super) fn daily_round_due_within(&self, time: Duration, wall: SystemTime) -> bool {
        let rounds = &self.coleweight_rounds;
        self.settings.leaderboards() && !rounds.running() && rounds.daily_due(wall + time)
    }

    pub(super) fn members_to_read(&self) -> impl Iterator<Item = PlayerUuid> {
        (self.listed_members().into_iter())
            .filter_map(|member| member.uuid)
            .filter(|uuid| !self.bridge_account.is(*uuid))
    }

    fn start_round(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let everyone = self.coleweight_rounds.daily_due(wall) || self.competition_round_due(wall);
        let only = (!everyone).then(|| self.unread_after_end(wall));
        if only.as_ref().is_some_and(HashSet::is_empty)
            || !self.bridge_account.in_guild()
            || !self.member_list_known()
            || self.member_list_finding()
            || self.global_places.reading()
            || self.fetches.coleweight_throttled(now).is_some()
        {
            return vec![];
        }
        self.global_places.reads_started(wall);
        self.coleweight_rounds.tried = Some(wall);
        if everyone {
            self.coleweight_rounds.last_start = Some(wall);
        }
        self.coleweight_rounds.running = Some(Round {
            start: wall,
            only,
            costs: None,
            reads: HashMap::new(),
            read_all: false,
        });
        let mut actions = vec![self.coleweight_rounds.save_start()];
        // Never refused, because no round starts during a pause.
        let costs = self.fetch_unless_paused(Fetch::ColeweightCosts, now);
        actions.extend(costs.unwrap_or_default());
        actions
    }

    // The first round that counts after the start or the end of a competition reads everyone, and
    // takes the place of the daily one.
    fn competition_round_due(&self, wall: SystemTime) -> bool {
        let Some(boundary) = self.competitions.boundary(wall) else {
            return false;
        };
        let counted = self.coleweight_gains.counted();
        counted.is_none_or(|at| at < boundary) && self.coleweight_rounds.can_try(wall)
    }

    // The members whose read at the end of a competition failed, while another try is due.
    fn unread_after_end(&self, wall: SystemTime) -> HashSet<PlayerUuid> {
        if !self.coleweight_rounds.can_try(wall) {
            return HashSet::new();
        }
        let unread = self.unread_competitors(wall);
        self.members_to_read()
            .filter(|uuid| unread.contains(uuid))
            .collect()
    }

    pub(super) fn coleweight_costs_fetched(&mut self, body: Option<&str>) -> Vec<Action> {
        let costs = body.and_then(cost_table);
        let rounds = &mut self.coleweight_rounds;
        let Some(mut round) = rounds.running.take() else {
            return vec![];
        };
        let Some(before) = round.costs.take() else {
            // The next round is due a day after the last, so the kept time moves back.
            let Some(costs) = costs else {
                if round.only.is_some() {
                    return vec![];
                }
                rounds.last_start = round.start.checked_sub(DAY - ROUND_AGAIN);
                return vec![rounds.save_start()];
            };
            // A new cost table sets new starting values, so everyone needs a read.
            if !self.coleweight_gains.knows_costs(&costs) {
                round.only = None;
            }
            // An answer from before the cost table can count by an older one.
            self.coleweight.forget_answers();
            round.costs = Some(costs);
            rounds.running = Some(round);
            return vec![];
        };
        let mut actions = vec![self.global_places.save()];
        let Some(after) = costs else {
            return actions;
        };
        let good = (round.reads.into_iter()).filter_map(|(uuid, (at, reading))| match reading {
            Reading::Good(read) => Some(GoodRead {
                uuid,
                at,
                read,
                moved: (self.join_dates.of(uuid).map(|date| date.joined))
                    .max(self.departures.last(uuid)),
            }),
            _ => None,
        });
        let reads = Reads {
            start: round.start,
            before,
            after,
            good: good.collect(),
        };
        actions.push(self.coleweight_gains.round_ended(reads));
        actions
    }
}
