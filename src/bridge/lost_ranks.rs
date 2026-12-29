use std::collections::HashSet;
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
            PlaceRead::Failed | PlaceRead::Missing => return None,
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

    fn loses_rank(&self, grace: &GracePeriod, needed: u32, at: SystemTime) -> bool {
        at >= grace.until && needed >= grace.place && !self.rank_records.demoting(grace.uuid)
    }

    // The members whom the run would demote by a place that it did not read again yet.
    pub(super) fn places_before_demotions(
        &self,
        rules: &[RankRule],
        promotions: &[Promotion],
        at: SystemTime,
        now: Instant,
    ) -> Vec<PlayerUuid> {
        if !self.demotes_for_places() || !self.rank_records.adopted() {
            return vec![];
        }
        (self.rank_records.graces().into_iter())
            .filter(|grace| {
                let uuid = grace.uuid;
                !self.auto_ranks.read_again.contains(&uuid)
                    && !promotions.iter().any(|promotion| promotion.uuid == uuid)
                    && self.promotion_on_its_way(uuid).is_none()
                    && matches!(self.place_check(rules, uuid, now),
                        Some(PlaceCheck::Lost { needed, .. }) if self.loses_rank(grace, needed, at))
            })
            .map(|grace| grace.uuid)
            .collect()
    }

    // What a run does with the places of the members whom nothing promotes, and the unknown rank that
    // holds back a demotion.
    pub(super) fn check_lost_places(
        &mut self,
        rules: &[RankRule],
        promoted: &HashSet<PlayerUuid>,
        at: SystemTime,
        now: Instant,
    ) -> (Vec<Action>, Option<Rank>) {
        if !self.demotes_for_places() || !self.rank_records.adopted() {
            return (vec![], None);
        }
        let mut members: Vec<(PlayerUuid, Rank)> = (self.listed_members().into_iter())
            .filter_map(|member| Some((member.uuid?, member.rank?.clone())))
            .filter(|(uuid, _)| {
                !promoted.contains(uuid) && self.promotion_on_its_way(*uuid).is_none()
            })
            .collect();
        members.sort_by_key(|&(uuid, _)| self.shown_name(&uuid).sort_key());
        let mut changes = RunChanges::default();
        let (mut warned, mut demotions) = (vec![], vec![]);
        let mut waits_for = None;
        for (uuid, rank) in members {
            let Some(check) = self.place_check(rules, uuid, now) else {
                continue;
            };
            let own = self.rank_records.gave(uuid, &rank);
            let grace = self.rank_records.grace(uuid).cloned();
            match (check, grace) {
                (PlaceCheck::Met, grace) => {
                    if !own {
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
                }
                (PlaceCheck::Lost { .. }, _) if !own => {}
                (PlaceCheck::Lost { needed, place }, Some(grace)) if needed >= grace.place => {
                    let missed = GracePeriod {
                        place: needed,
                        met: None,
                        ..grace.clone()
                    };
                    if self.loses_rank(&grace, needed, at) {
                        if let Some(unknown) = self.unplaced_below(rules, place) {
                            waits_for.get_or_insert(unknown);
                        } else if let Some(to) = self.rank_below(rules, &rank, place) {
                            demotions.push(PendingDemotion {
                                uuid,
                                from: rank,
                                to,
                                needed,
                                place,
                            });
                        }
                    }
                    if missed != grace {
                        changes.graces.push(missed);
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
                    changes.graces.push(grace);
                }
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
