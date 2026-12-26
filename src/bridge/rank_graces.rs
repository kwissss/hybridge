use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use super::answer_style::thousands;
use super::auto_rank_places::PlaceRead;
use super::auto_ranks::{DAY, Promotion};
use super::coleweight::{meets_place, top};
use super::member_list::{ListWanted, Membership};
use super::rank_grace_notices::GraceNotices;
use super::runner::{Outcome, STOPPED};
use super::send_queue::LineId;
use super::{Action, Core, Part, PlayerUuid, Rank, RankRule, RowChanges};

const WEEK: Duration = Duration::from_secs(7 * 86_400);

// The last rank that automatic ranks gave or adopted for a member. Any other rank on the ladder
// was given by hand.
#[derive(Debug, Clone, PartialEq)]
pub struct GivenRank {
    pub uuid: PlayerUuid,
    pub rank: Rank,
}

// The time that a member keeps a rank whose place they lost.
#[derive(Debug, Clone, PartialEq)]
pub struct GracePeriod {
    pub uuid: PlayerUuid,
    pub rank: Rank,
    // The place that the rank asked for at the last run.
    pub place: u32,
    pub until: SystemTime,
    // When the read came that first met the place again. A miss clears it.
    pub met: Option<SystemTime>,
}

// An automatic demotion, from before its line goes out until Hypixel confirms it.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingDemotion {
    pub uuid: PlayerUuid,
    pub from: Rank,
    pub to: Rank,
    // The place that the old rank asked for.
    pub needed: u32,
    // The member's place, or None while their SkyBlock API was hidden.
    pub place: Option<u32>,
}

impl PendingDemotion {
    // For the audit entry.
    pub(super) fn reason(&self) -> String {
        let why = match self.place {
            Some(place) => format!("theirs is {}", thousands(place.into())),
            None => "their SkyBlock API is hidden".into(),
        };
        let needed = top(self.needed);
        format!(
            "From {} to {}, because {} asks for a global place in {needed}, and {why}.",
            self.from, self.to, self.from
        )
    }
}

// A line of a demotion that this process sent or will send.
struct DemotionLine {
    queued: LineId,
    // Hypixel's answer came, and its audit entry went out.
    answered: bool,
}

// How a member stands against the place that their rank asks for.
pub(super) enum PlaceCheck {
    Met,
    // With the place, or None while their SkyBlock API is hidden.
    Lost { needed: u32, place: Option<u32> },
}

#[derive(Default)]
pub(super) struct RankGraces {
    adopted: bool,
    given: HashMap<PlayerUuid, Rank>,
    graces: HashMap<PlayerUuid, GracePeriod>,
    pending: HashMap<PlayerUuid, PendingDemotion>,
    lines: HashMap<PlayerUuid, DemotionLine>,
    pub(super) notices: GraceNotices,
}

fn sorted<T>(rows: &HashMap<PlayerUuid, T>) -> Vec<PlayerUuid> {
    let mut uuids: Vec<PlayerUuid> = rows.keys().copied().collect();
    uuids.sort();
    uuids
}

fn written<T>(rows: Vec<T>, part: impl FnOnce(RowChanges<T>) -> Part) -> Option<Action> {
    (!rows.is_empty()).then(|| {
        Action::Save(part(RowChanges {
            written: rows,
            removed: vec![],
        }))
    })
}

impl RankGraces {
    pub(super) fn new(
        adopted: bool,
        given: Vec<GivenRank>,
        graces: Vec<GracePeriod>,
        pending: Vec<PendingDemotion>,
    ) -> Self {
        RankGraces {
            adopted,
            given: (given.into_iter())
                .map(|row| (row.uuid, row.rank))
                .collect(),
            graces: (graces.into_iter()).map(|row| (row.uuid, row)).collect(),
            pending: (pending.into_iter()).map(|row| (row.uuid, row)).collect(),
            ..RankGraces::default()
        }
    }

    pub(super) fn grace(&self, uuid: PlayerUuid) -> Option<&GracePeriod> {
        self.graces.get(&uuid)
    }

    fn give(&mut self, uuid: PlayerUuid, rank: Rank) -> Option<Action> {
        if self.given.get(&uuid) == Some(&rank) {
            return None;
        }
        self.given.insert(uuid, rank.clone());
        written(vec![GivenRank { uuid, rank }], Part::GivenRanks)
    }

    fn take(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let taken = (uuids.into_iter())
            .filter(|uuid| self.given.remove(uuid).is_some())
            .collect();
        RowChanges::removed(taken, Part::GivenRanks)
    }

    fn end(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let ended = (uuids.into_iter())
            .filter(|uuid| self.graces.remove(uuid).is_some())
            .collect();
        RowChanges::removed(ended, Part::GracePeriods)
    }

    fn settled(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let settled = (uuids.into_iter())
            .filter(|uuid| self.pending.remove(uuid).is_some())
            .collect();
        RowChanges::removed(settled, Part::PendingDemotions)
    }
}

impl Core {
    fn demotes_for_places(&self) -> bool {
        self.settings.auto_ranks()
            && self.settings.coleweight()
            && self.settings.demote_lost_place()
    }

    // None while the bridge does not know, and for a rank that nobody can lose this way.
    pub(super) fn place_check(
        &self,
        rules: &[RankRule],
        uuid: PlayerUuid,
        now: Instant,
    ) -> Option<PlaceCheck> {
        let rank = self.listed_rank(uuid)?;
        let ladder = self.ladder(rules);
        let at = ladder.iter().position(|rule| rule.rank == *rank)?;
        if self.bridge_account.is(uuid) {
            return None;
        }
        let Some(needed) = ladder[at].global_place else {
            return Some(PlaceCheck::Met);
        };
        let place = match self.auto_ranks.places.read(uuid, self.wall_time(now)) {
            PlaceRead::Known(place) => place,
            PlaceRead::Failed | PlaceRead::Missing => return None,
        };
        if meets_place(place, needed) {
            return Some(PlaceCheck::Met);
        }
        let can_demote = at > 0 && self.rank_reach().reaches_rank(rank);
        can_demote.then_some(PlaceCheck::Lost { needed, place })
    }

    // The rank below that the member keeps. Everybody meets the start.
    fn rank_below(&self, rules: &[RankRule], from: &Rank, place: Option<u32>) -> Option<Rank> {
        let mut below: Vec<&RankRule> = (self.ladder(rules).into_iter())
            .take_while(|rule| rule.rank != *from)
            .collect();
        let start = below.first()?.rank.clone();
        below.reverse();
        let next = match place {
            None => below.first(),
            Some(_) => (below.iter()).find(|rule| {
                rule.global_place
                    .is_none_or(|lowest| meets_place(place, lowest))
            }),
        };
        Some(next.map_or(start, |rule| rule.rank.clone()))
    }

    // The switches turn on and off here, and a rule without its place ends the grace periods of
    // its rank.
    pub(super) fn rank_graces_tick(&mut self) -> Vec<Action> {
        if !self.demotes_for_places() {
            return self.forget_given_ranks();
        }
        if !self.rank_graces.adopted {
            return self.adopt_ranks();
        }
        let rules = &self.auto_ranks.rules;
        let placed = |rank: &Rank| {
            (rules.iter()).any(|rule| rule.rank == *rank && rule.global_place.is_some())
        };
        let mut ended = sorted(&self.rank_graces.graces);
        ended.retain(|uuid| !placed(&self.rank_graces.graces[uuid].rank));
        self.end_graces(ended)
    }

    fn forget_given_ranks(&mut self) -> Vec<Action> {
        if !self.rank_graces.adopted {
            return vec![];
        }
        self.rank_graces.adopted = false;
        let mut actions = vec![Action::Save(Part::RanksAdopted(false))];
        actions.extend(self.end_graces(sorted(&self.rank_graces.graces)));
        actions.extend(self.rank_graces.take(sorted(&self.rank_graces.given)));
        actions
    }

    // The ranks count as the bridge's own, so nobody loses one without a grace period.
    fn adopt_ranks(&mut self) -> Vec<Action> {
        if !self.member_list_known() {
            return vec![];
        }
        let mut adopted = Vec::new();
        for member in self.listed_members() {
            let Some(rank) = member.rank else {
                continue;
            };
            match member.uuid {
                Some(uuid) if !self.bridge_account.is(uuid) => adopted.push(GivenRank {
                    uuid,
                    rank: rank.clone(),
                }),
                Some(_) => {}
                None if self.auto_ranks.rules.iter().any(|rule| rule.rank == *rank) => {
                    return vec![];
                }
                None => {}
            }
        }
        adopted.sort_by_key(|given| given.uuid);
        self.rank_graces.adopted = true;
        self.rank_graces.given = (adopted.iter())
            .map(|given| (given.uuid, given.rank.clone()))
            .collect();
        let mut actions: Vec<Action> = written(adopted, Part::GivenRanks).into_iter().collect();
        actions.push(Action::Save(Part::RanksAdopted(true)));
        actions
    }

    // A demotion whose line still waits goes with its grace period. A line that is out gets its
    // answer, but a refusal for speed doesn't send it again.
    fn end_graces(&mut self, uuids: Vec<PlayerUuid>) -> Vec<Action> {
        let mut withdrawn = Vec::new();
        for uuid in &uuids {
            let Some(queued) = self.rank_graces.lines.get(uuid).map(|line| line.queued) else {
                continue;
            };
            if self.runner.waits_to_go_out(queued) {
                self.rank_graces.lines.remove(uuid);
                withdrawn.push(*uuid);
            }
            self.withdraw(queued);
        }
        let mut actions = self.rank_graces.settled(withdrawn);
        actions.extend(self.rank_graces.end(uuids));
        actions
    }

    fn loses_rank(&self, grace: &GracePeriod, needed: u32, at: SystemTime) -> bool {
        at >= grace.until
            && needed >= grace.place
            && !self.rank_graces.lines.contains_key(&grace.uuid)
    }

    // The members whom the run would demote by a place that it did not read again yet.
    pub(super) fn places_before_demotions(
        &self,
        rules: &[RankRule],
        promotions: &[Promotion],
        at: SystemTime,
        now: Instant,
    ) -> Vec<PlayerUuid> {
        if !self.demotes_for_places() || !self.rank_graces.adopted {
            return vec![];
        }
        let mut uuids = sorted(&self.rank_graces.graces);
        uuids.retain(|uuid| {
            !self.auto_ranks.places.again.contains(uuid)
                && !promotions.iter().any(|promotion| promotion.uuid == *uuid)
                && matches!(self.place_check(rules, *uuid, now), Some(PlaceCheck::Lost { needed, .. })
                    if self.loses_rank(&self.rank_graces.graces[uuid], needed, at))
        });
        uuids
    }

    // What a run does with the places of the members whom it did not promote.
    pub(super) fn check_lost_places(
        &mut self,
        rules: &[RankRule],
        promoted: &HashSet<PlayerUuid>,
        at: SystemTime,
        now: Instant,
    ) -> Vec<Action> {
        if !self.demotes_for_places() || !self.rank_graces.adopted {
            return vec![];
        }
        let mut members: Vec<(PlayerUuid, Rank)> = (self.listed_members().into_iter())
            .filter_map(|member| Some((member.uuid?, member.rank?.clone())))
            .filter(|(uuid, _)| !promoted.contains(uuid))
            .collect();
        members.sort_by_key(|&(uuid, _)| self.shown_name(&uuid).sort_key());
        let (mut given, mut changed, mut ended, mut demotions) = (vec![], vec![], vec![], vec![]);
        let mut warned = vec![];
        for (uuid, rank) in members {
            let Some(check) = self.place_check(rules, uuid, now) else {
                continue;
            };
            let own = self.rank_graces.given.get(&uuid) == Some(&rank);
            let grace = self.rank_graces.graces.get(&uuid).cloned();
            match (check, grace) {
                (PlaceCheck::Met, grace) => {
                    if !own {
                        given.push(GivenRank { uuid, rank });
                    }
                    match grace {
                        Some(grace) if grace.met.is_none() => changed.push(GracePeriod {
                            met: self.auto_ranks.places.read_at(uuid),
                            ..grace
                        }),
                        // Two runs can take one read, which counts for less than a day. Confirmed
                        // rules start a run at once, and a round can start after its run.
                        Some(grace)
                            if (grace.met).is_some_and(|met| {
                                at.duration_since(met).unwrap_or_default() >= DAY
                            }) =>
                        {
                            ended.push(uuid);
                        }
                        _ => {}
                    }
                }
                (PlaceCheck::Lost { .. }, _) if !own => {}
                (PlaceCheck::Lost { needed, place }, Some(grace)) if needed >= grace.place => {
                    let missed = GracePeriod {
                        place: needed,
                        met: None,
                        ..grace.clone()
                    };
                    if self.loses_rank(&grace, needed, at)
                        && let Some(to) = self.rank_below(rules, &rank, place)
                    {
                        demotions.push(PendingDemotion {
                            uuid,
                            from: rank,
                            to,
                            needed,
                            place,
                        });
                    }
                    if missed != grace {
                        changed.push(missed);
                    }
                }
                // Without a grace period, or with one for a wider place.
                (PlaceCheck::Lost { needed, place }, _) => {
                    let grace = GracePeriod {
                        uuid,
                        rank,
                        place: needed,
                        until: at + WEEK,
                        met: None,
                    };
                    warned.push((grace.clone(), place));
                    changed.push(grace);
                }
            }
        }
        let graces = &mut self.rank_graces;
        (graces.given).extend(given.iter().map(|row| (row.uuid, row.rank.clone())));
        (graces.graces).extend(changed.iter().map(|row| (row.uuid, row.clone())));
        let mut actions: Vec<Action> = written(given, Part::GivenRanks).into_iter().collect();
        actions.extend(written(changed, Part::GracePeriods));
        actions.extend(graces.end(ended));
        for (grace, place) in warned {
            actions.extend(self.warn_of_lost_place(&grace, place, now));
        }
        for demotion in demotions {
            actions.extend(self.demote(demotion, now));
        }
        actions
    }

    pub(super) fn demotion_queued(
        &mut self,
        demotion: PendingDemotion,
        queued: LineId,
    ) -> Vec<Action> {
        let line = DemotionLine {
            queued,
            answered: false,
        };
        self.rank_graces.lines.insert(demotion.uuid, line);
        (self.rank_graces.pending).insert(demotion.uuid, demotion.clone());
        (written(vec![demotion], Part::PendingDemotions).into_iter()).collect()
    }

    // Without an answer, Hypixel can still have made the change, which the member list then shows.
    pub(super) fn demotion_answered(
        &mut self,
        uuid: PlayerUuid,
        outcome: &Outcome,
        now: Instant,
    ) -> Vec<Action> {
        match outcome {
            Outcome::Answered(_) => {
                if let Some(line) = self.rank_graces.lines.get_mut(&uuid) {
                    line.answered = true;
                }
                return vec![];
            }
            Outcome::Failed(reason) if reason == STOPPED => {}
            Outcome::Failed(_) | Outcome::Forbidden(_) => {
                self.rank_graces.lines.remove(&uuid);
                return self.rank_graces.settled(vec![uuid]);
            }
            Outcome::NoAnswer => self.want_member_list(ListWanted::Fresh, now),
        }
        self.rank_graces.lines.remove(&uuid);
        vec![]
    }

    // Whether the bridge sent the demotion of this member to this rank, also before a restart.
    pub(super) fn demotion_went_out(&self, uuid: PlayerUuid, rank: &Rank) -> bool {
        let graces = &self.rank_graces;
        (graces.pending.get(&uuid)).is_some_and(|demotion| demotion.to == *rank)
            && !(graces.lines.get(&uuid))
                .is_some_and(|line| self.runner.waits_to_go_out(line.queued))
    }

    pub(super) fn demotions_unconfirmed(&self) -> bool {
        !self.rank_graces.lines.is_empty()
    }

    pub(super) fn demotion_confirmed(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let Some(demotion) = self.rank_graces.pending.get(&uuid).cloned() else {
            return vec![];
        };
        let line = self.rank_graces.lines.remove(&uuid);
        let mut actions = Vec::new();
        if self.rank_graces.adopted {
            actions.extend(self.rank_graces.give(uuid, demotion.to.clone()));
        }
        actions.extend(self.rank_graces.end(vec![uuid]));
        actions.extend(self.rank_graces.settled(vec![uuid]));
        if !line.is_some_and(|line| line.answered) {
            actions.push(self.demotion_entry(&demotion));
        }
        actions.extend(self.tell_of_demotion(&demotion, now));
        actions
    }

    // The bridge gave the member this rank, or somebody else changed it or the member left.
    pub(super) fn given_rank_changed(
        &mut self,
        uuid: PlayerUuid,
        own: Option<Rank>,
    ) -> Vec<Action> {
        let mut actions = self.end_graces(vec![uuid]);
        match own {
            Some(rank) if self.rank_graces.adopted => {
                actions.extend(self.rank_graces.give(uuid, rank));
            }
            _ => actions.extend(self.rank_graces.take(vec![uuid])),
        }
        actions
    }

    // The list shows the rank changes and the leaves that the bridge did not see, and what became
    // of a demotion that Hypixel did not answer. A line that is out gets its own answer.
    pub(super) fn given_ranks_listed(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for uuid in sorted(&self.rank_graces.pending) {
            if self.rank_graces.lines.contains_key(&uuid) {
                continue;
            }
            match self.listed_rank(uuid) {
                Some(rank) if self.demotion_went_out(uuid, rank) => {
                    actions.extend(self.demotion_confirmed(uuid, now));
                }
                None if self.membership(uuid) != Membership::Outside => {}
                _ => actions.extend(self.rank_graces.settled(vec![uuid])),
            }
        }
        let changed = |uuid: &PlayerUuid, rank: &Rank| match self.listed_rank(*uuid) {
            Some(listed) => listed != rank,
            None => self.membership(*uuid) == Membership::Outside,
        };
        let graces = &self.rank_graces;
        let mut taken = sorted(&graces.given);
        taken.retain(|uuid| changed(uuid, &graces.given[uuid]));
        let mut ended = sorted(&graces.graces);
        ended.retain(|uuid| changed(uuid, &graces.graces[uuid].rank));
        actions.extend(self.end_graces(ended));
        actions.extend(self.rank_graces.take(taken));
        actions
    }
}
