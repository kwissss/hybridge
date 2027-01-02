use std::time::{Duration, Instant, SystemTime};

use super::auto_ranks::{DAY, Promotion};
use super::coleweight::meets_place;
use super::global_places::PlaceRead;
use super::rank_records::RunChanges;
use super::{Action, Core, GivenRank, GracePeriod, PendingDemotion, PlayerUuid, Rank, RankRule};

const WEEK: Duration = Duration::from_secs(7 * 86_400);

// How a member stands against the place that their rank asks for.
pub(super) enum PlaceCheck {
    Met,
    // With the place, or None while their SkyBlock API is hidden.
    Lost { needed: u32, place: Option<u32> },
}

// What a run does with a member by the place that their rank asks for.
pub(super) enum RankOutcome {
    Kept,
    GraceStarts { needed: u32, place: Option<u32> },
    GraceGoesOn { needed: u32 },
    // The rank is lost by a place that the run did not read again yet.
    ReadAgain,
    // A rank below has no known place on the ladder, so the demotion could skip it.
    Waits { needed: u32, unknown: Rank },
    Demoted(PendingDemotion),
}

// Whether a member with this place, or with a hidden API, stops at the rank on the way down.
fn keeps(rule: &RankRule, place: Option<u32>) -> bool {
    place.is_none() || (rule.global_place).is_none_or(|lowest| meets_place(place, lowest))
}

impl Core {
    pub(super) fn demotes_for_places(&self) -> bool {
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
        let place = match self.global_places.read(uuid, self.wall_time(now)) {
            PlaceRead::Known(place) => place,
            PlaceRead::Unread(_) | PlaceRead::Missing => return None,
        };
        if meets_place(place, needed) {
            return Some(PlaceCheck::Met);
        }
        let can_demote = at > 0 && self.rank_reach().reaches_rank(rank);
        can_demote.then_some(PlaceCheck::Lost { needed, place })
    }

    // A rank that a member with this place keeps, but whose own place on the ladder is not known. A
    // demotion could skip it.
    pub(super) fn unplaced_below(&self, rules: &[RankRule], place: Option<u32>) -> Option<Rank> {
        let mut unplaced = self.unplaced(rules);
        let rule = unplaced.find(|rule| keeps(rule, place))?;
        Some(rule.rank.clone())
    }

    // The rank below that the member keeps. Everybody meets the start.
    fn rank_below(&self, rules: &[RankRule], from: &Rank, place: Option<u32>) -> Option<Rank> {
        let mut below: Vec<&RankRule> = (self.ladder(rules).into_iter())
            .take_while(|rule| rule.rank != *from)
            .collect();
        let start = below.first()?.rank.clone();
        below.reverse();
        let next = below.iter().find(|rule| keeps(rule, place));
        Some(next.map_or(start, |rule| rule.rank.clone()))
    }

    // The switches turn on and off here, and a rule without its place ends the grace periods of
    // its rank.
    pub(super) fn rank_graces_tick(&mut self) -> Vec<Action> {
        if !self.demotes_for_places() {
            return self.forget_given_ranks();
        }
        if !self.rank_records.adopted() {
            return self.adopt_ranks();
        }
        let rules = &self.auto_ranks.rules;
        let placed = |rank: &Rank| {
            (rules.iter()).any(|rule| rule.rank == *rank && rule.global_place.is_some())
        };
        let ended = (self.rank_records.graces().into_iter())
            .filter(|grace| !placed(&grace.rank))
            .map(|grace| grace.uuid)
            .collect();
        self.end_graces(ended)
    }

    // The only place that decides a demotion. None when there is nothing to decide.
    fn rank_outcome(
        &self,
        rules: &[RankRule],
        uuid: PlayerUuid,
        rank: &Rank,
        at: SystemTime,
        now: Instant,
    ) -> Option<RankOutcome> {
        let (needed, place) = match self.place_check(rules, uuid, now)? {
            PlaceCheck::Met => return Some(RankOutcome::Kept),
            PlaceCheck::Lost { needed, place } => (needed, place),
        };
        if !self.rank_records.gave(uuid, rank) {
            return None;
        }
        // A grace period for a wider place does not count.
        let grace = (self.rank_records.grace(uuid)).filter(|grace| needed >= grace.place);
        let Some(grace) = grace else {
            return Some(RankOutcome::GraceStarts { needed, place });
        };
        if at < grace.until || self.rank_records.demoting(uuid) {
            return Some(RankOutcome::GraceGoesOn { needed });
        }
        if !self.auto_ranks.marked_read_again(uuid) {
            return Some(RankOutcome::ReadAgain);
        }
        if let Some(unknown) = self.unplaced_below(rules, place) {
            return Some(RankOutcome::Waits { needed, unknown });
        }
        Some(RankOutcome::Demoted(PendingDemotion {
            uuid,
            from: rank.clone(),
            to: self.rank_below(rules, rank, place)?,
            needed,
            place,
        }))
    }

    // For the members whom nothing promotes, by name.
    pub(super) fn rank_outcomes(
        &self,
        rules: &[RankRule],
        promotions: &[Promotion],
        at: SystemTime,
        now: Instant,
    ) -> Vec<(PlayerUuid, Rank, RankOutcome)> {
        if !self.demotes_for_places() || !self.rank_records.adopted() {
            return vec![];
        }
        let mut outcomes: Vec<(PlayerUuid, Rank, RankOutcome)> =
            (self.listed_members().into_iter())
                .filter_map(|member| Some((member.uuid?, member.rank?)))
                .filter(|&(uuid, _)| {
                    !promotions.iter().any(|promotion| promotion.uuid == uuid)
                        && self.promotion_on_its_way(uuid).is_none()
                })
                .filter_map(|(uuid, rank)| {
                    let outcome = self.rank_outcome(rules, uuid, rank, at, now)?;
                    Some((uuid, rank.clone(), outcome))
                })
                .collect();
        outcomes.sort_by_key(|(uuid, ..)| self.shown_name(uuid).sort_key());
        outcomes
    }

    // Also gives the unknown rank that holds back a demotion.
    pub(super) fn apply_rank_outcomes(
        &mut self,
        outcomes: Vec<(PlayerUuid, Rank, RankOutcome)>,
        at: SystemTime,
        now: Instant,
    ) -> (Vec<Action>, Option<Rank>) {
        let mut changes = RunChanges::default();
        let (mut warned, mut demotions) = (vec![], vec![]);
        let mut waits_for = None;
        for (uuid, rank, outcome) in outcomes {
            let grace = self.rank_records.grace(uuid).cloned();
            let needed = match outcome {
                RankOutcome::Kept => {
                    if !self.rank_records.gave(uuid, &rank) {
                        changes.given.push(GivenRank { uuid, rank });
                    }
                    match grace {
                        Some(grace) if grace.met.is_none() => changes.graces.push(GracePeriod {
                            met: self.global_places.read_at(uuid),
                            ..grace
                        }),
                        // Two runs can take one read, which counts for less than a day. Confirmed
                        // rules start a run at once, and a round can start after its run.
                        Some(grace)
                            if (grace.met).is_some_and(|met| {
                                at.duration_since(met).unwrap_or_default() >= DAY
                            }) =>
                        {
                            changes.ended.push(uuid);
                        }
                        _ => {}
                    }
                    continue;
                }
                RankOutcome::GraceStarts { needed, place } => {
                    let grace = GracePeriod {
                        uuid,
                        rank,
                        place: needed,
                        until: at + WEEK,
                        met: None,
                    };
                    warned.push((grace.clone(), place));
                    changes.graces.push(grace);
                    continue;
                }
                RankOutcome::ReadAgain => continue,
                RankOutcome::GraceGoesOn { needed } => needed,
                RankOutcome::Waits { needed, unknown } => {
                    waits_for.get_or_insert(unknown);
                    needed
                }
                RankOutcome::Demoted(demotion) => {
                    let needed = demotion.needed;
                    demotions.push(demotion);
                    needed
                }
            };
            if let Some(grace) = grace
                && (grace.place, grace.met) != (needed, None)
            {
                changes.graces.push(GracePeriod {
                    place: needed,
                    met: None,
                    ..grace
                });
            }
        }
        let mut actions = self.rank_records.run_changed(changes);
        for (grace, place) in warned {
            actions.extend(self.warn_of_lost_place(&grace, place, now));
        }
        for demotion in demotions {
            actions.extend(self.demote(demotion, now));
        }
        (actions, waits_for)
    }
}
