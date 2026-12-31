use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime};

use super::cards::{YELLOW, alert};
use super::disabled::{Feature, notice};
use super::global_places::PlaceRead;
use super::guild_ranks::{Place, Rank};
use super::held_demotions::HeldDemotions;
use super::member_list::ListWanted;
use super::rank_rule::{RankRule, has_conditions};
use super::requester::Caller;
use super::shown_name::ShownName;
use super::{Action, AlertKind, Core, Mark, Part, PlayerUuid};

pub(super) const DAY: Duration = Duration::from_secs(86_400);
// A run that missed data runs again after this long, instead of a day.
const RUN_AGAIN: Duration = Duration::from_secs(3600);
// How long a run that is due waits for a round of the leaderboards. Each start sets the time of
// the next one, so a run that starts just before its round does so again on each later day, and
// can take the places of the day before.
const ROUND_WAIT: Duration = Duration::from_secs(600);

const READING_LIST: &str = "Still reading the member list.";

pub(super) struct Promotion {
    pub(super) uuid: PlayerUuid,
    pub(super) name: ShownName,
    pub(super) from: Rank,
    pub(super) to: Rank,
    pub(super) rule: RankRule,
    // Whoever asked for the check that gives it. None for the daily run.
    pub(super) by: Option<Caller>,
}

// What rules can do for a member of the guild.
pub(super) enum Climb<'a> {
    // The rules have no rule for the member's rank, or the member is the bridge account.
    Unchanged,
    // Somebody demoted the member.
    Held,
    Rises(Prospects<'a>),
}

// The ranks above a member's own that rules can give, with what the bridge knows of the member.
pub(super) struct Prospects<'a> {
    higher: Vec<(Place, &'a RankRule)>,
    // None until !nextrank fills in what it read, as is the level.
    pub(super) experience: Option<u64>,
    pub(super) days: Option<u64>,
    pub(super) level: Option<u64>,
    pub(super) place: Option<u32>,
}

impl<'a> Prospects<'a> {
    pub(super) fn want_level(&self) -> bool {
        self.higher.iter().any(|(_, rule)| rule.level.is_some())
    }

    pub(super) fn want_place(&self) -> bool {
        self.higher
            .iter()
            .any(|(_, rule)| rule.global_place.is_some())
    }

    pub(super) fn want_experience(&self) -> bool {
        self.higher
            .iter()
            .any(|(_, rule)| rule.experience.is_some())
    }

    // A days rule could move the member, but they have no join date.
    pub(super) fn want_join_date(&self) -> bool {
        self.days.is_none() && self.higher.iter().any(|(_, rule)| rule.days.is_some())
    }

    pub(super) fn next(&self) -> Option<&'a RankRule> {
        let next = self.higher.iter().min_by_key(|&&(to, _)| to);
        next.map(|&(_, rule)| rule)
    }

    fn keep_daily(&mut self) {
        self.higher.retain(|(_, rule)| rule.given_daily());
    }

    // The highest rank whose conditions the member meets.
    pub(super) fn best(&self) -> Option<(Place, &'a RankRule)> {
        (self.higher.iter().copied())
            .filter(|(_, rule)| rule.meets(self.experience, self.days, self.level, self.place))
            .max_by_key(|&(to, _)| to)
    }
}

// The promotions that the daily run gives by rules now, and what they still wait for.
#[derive(Default)]
pub(super) struct Judgement {
    pub(super) promotions: Vec<Promotion>,
    pub(super) held: Vec<(ShownName, Rank)>,
    // The members whose coleweight place the rules read: everybody on the ladder while a rule asks
    // for a place.
    pub(super) places_wanted: usize,
    pub(super) places_missing: Vec<PlayerUuid>,
    // The members whose read failed, who stay at their rank.
    pub(super) places_failed: Vec<ShownName>,
    pub(super) waiting: Option<&'static str>,
    // The members of chosen ranks whose listed name has no answer yet, or a failed one.
    pub(super) unknown: Vec<String>,
    // The members of chosen ranks whose listed name no player has. Nothing waits for them.
    pub(super) left_out: Vec<ShownName>,
    // The members whom a days rule could move but who have no join date.
    pub(super) no_join_date: usize,
}

impl Judgement {
    pub(super) fn complete(&self) -> bool {
        !self.blocked() && self.places_missing.is_empty()
    }

    // Something other than a place is missing. A run reads the places itself.
    fn blocked(&self) -> bool {
        self.waiting.is_some() || !self.unknown.is_empty()
    }
}

#[derive(Default)]
pub(super) struct AutoRanks {
    pub(super) rules: Vec<RankRule>,
    last_run: Option<SystemTime>,
    // The members whose place the run that is on reads again before it demotes them.
    pub(super) read_again: HashSet<PlayerUuid>,
    running: bool,
    // The last run missed data, and its alert went out.
    missed: bool,
    // The last run had a failed read of a place, and its alert went out.
    pub(super) places_alerted: bool,
    // Whom the last full run left out and an alert named, by lowercase listed name, because no
    // player has the name and so no UUID stands for it.
    pub(super) left_out: HashSet<String>,
    pub(super) held: HeldDemotions,
}

impl AutoRanks {
    pub(super) fn new(rules: Vec<RankRule>, last_run: Option<SystemTime>) -> Self {
        AutoRanks {
            rules,
            last_run,
            ..AutoRanks::default()
        }
    }

    // The start of the run that is on, if one is.
    pub(super) fn run_since(&self) -> Option<SystemTime> {
        self.last_run.filter(|_| self.running)
    }
}

impl Core {
    // The rules whose rank the guild has, lowest first. The lowest is the start.
    pub(super) fn ladder<'a>(&self, rules: &'a [RankRule]) -> Vec<&'a RankRule> {
        let ranks = self.guild_ranks();
        let mut ladder: Vec<(Place, &RankRule)> = rules
            .iter()
            .filter_map(|rule| Some((ranks.place(&rule.rank)?, rule)))
            .collect();
        ladder.sort_by_key(|&(place, _)| place);
        ladder.into_iter().map(|(_, rule)| rule).collect()
    }

    // The rules whose rank can be anywhere on the ladder: the member list does not name it, and the
    // guild data never named the guild's ranks.
    pub(super) fn unplaced<'a>(&self, rules: &'a [RankRule]) -> impl Iterator<Item = &'a RankRule> {
        let ranks = self.guild_ranks();
        (rules.iter())
            .filter(|rule| ranks.named().ranks.is_empty() && ranks.place(&rule.rank).is_none())
    }

    // The lowest rank above the start without a condition, which keeps the rules from use.
    pub(super) fn needs_condition(&self, rules: &[RankRule]) -> Option<Rank> {
        let ladder = self.ladder(rules);
        let rule = ladder
            .into_iter()
            .skip(1)
            .find(|rule| !has_conditions(rule))?;
        Some(rule.rank.clone())
    }

    // A problem for each rank above the start that no run can give.
    pub(super) fn closed_ranks(&self, rules: &[RankRule]) -> Vec<String> {
        let reach = self.rank_reach();
        let warning = self.mark(Mark::Warning);
        (self.ladder(rules).into_iter().skip(1))
            .filter_map(|rule| {
                let why = if reach.account().is_some() && !reach.reaches_rank(&rule.rank) {
                    "because it is not below the bridge account's rank."
                } else if rule.global_place.is_some() && !self.settings.coleweight() {
                    "while coleweight is off on the Commands page."
                } else {
                    return None;
                };
                let nobody = format!("Nobody can move up to {}", rule.rank);
                Some(notice(&warning, &nobody, why))
            })
            .collect()
    }

    // None while the member's rank is not known.
    pub(super) fn climb<'a>(
        &self,
        rules: &'a [RankRule],
        uuid: PlayerUuid,
        now: Instant,
    ) -> Option<Climb<'a>> {
        let ranks = self.guild_ranks();
        let from = self.member_place(uuid)?;
        let facts = self.member_facts(uuid);
        let chosen = rules
            .iter()
            .any(|rule| ranks.place(&rule.rank) == Some(from));
        if !chosen || facts.bridge_account {
            return Some(Climb::Unchanged);
        }
        if self.rank_records.held(uuid) {
            return Some(Climb::Held);
        }
        let reach = self.rank_reach();
        let higher = rules
            .iter()
            .filter_map(|rule| Some((ranks.place(&rule.rank)?, rule)))
            .filter(|&(to, rule)| to > from && reach.reaches(to) && has_conditions(rule))
            .collect();
        Some(Climb::Rises(Prospects {
            higher,
            experience: None,
            days: facts.days_in_guild(self.wall_time(now)),
            level: None,
            place: self.known_place(uuid, now),
        }))
    }

    // The promotions alone, because rank_outcome decides who moves down. The rules decide the
    // ranks here, so no officer's rank limit applies, only the rank reach.
    pub(super) fn judge(&self, rules: &[RankRule], now: Instant) -> Judgement {
        let mut judgement = Judgement::default();
        if !self.member_list_known() {
            judgement.waiting = Some(READING_LIST);
            return judgement;
        }
        let reads_places =
            self.settings.coleweight() && rules.iter().any(|rule| rule.global_place.is_some());
        let ranks = self.guild_ranks();
        let place = |rank: &Rank| ranks.place(rank);
        for member in self.listed_members() {
            let Some(from) = member.rank.and_then(place) else {
                continue;
            };
            let name = member.name;
            let Some(uuid) = member.uuid else {
                if rules.iter().any(|rule| place(&rule.rank) == Some(from)) {
                    if self.member_list_has_old_name(name.plain()) {
                        judgement.left_out.push(name);
                    } else {
                        judgement.unknown.push(name.plain().to_string());
                    }
                }
                continue;
            };
            let climb = match self.climb(rules, uuid, now) {
                None | Some(Climb::Unchanged) => continue,
                Some(climb) => climb,
            };
            let mut place_failed = false;
            if reads_places {
                judgement.places_wanted += 1;
                match self.global_places.read(uuid, self.wall_time(now)) {
                    PlaceRead::Known(_) => {}
                    PlaceRead::Missing => judgement.places_missing.push(uuid),
                    PlaceRead::Failed => {
                        judgement.places_failed.push(name.clone());
                        place_failed = true;
                    }
                }
            }
            let Climb::Rises(mut prospects) = climb else {
                judgement.held.push((name, ranks.rank(from).clone()));
                continue;
            };
            prospects.keep_daily();
            judgement.no_join_date += usize::from(prospects.want_join_date());
            if !place_failed && let Some((to, rule)) = prospects.best() {
                judgement.promotions.push(Promotion {
                    uuid,
                    name,
                    from: ranks.rank(from).clone(),
                    to: ranks.rank(to).clone(),
                    rule: rule.clone(),
                    by: None,
                });
            }
        }
        judgement
            .promotions
            .sort_by_key(|promotion| promotion.name.sort_key());
        judgement.held.sort_by_key(|(name, _)| name.sort_key());
        judgement.places_failed.sort_by_key(ShownName::sort_key);
        judgement.left_out.sort_by_key(ShownName::sort_key);
        judgement
    }

    pub(super) fn ranks_can_run(&self) -> bool {
        self.auto_ranks.rules.len() > 1
            && self.can_run(Feature::AutoRanks)
            && self.connections.ready()
            && self.bridge_account.may_run_ranks()
    }

    // Without a last run, such as after new rules, the run waits for nothing.
    fn run_due(&self, wall: SystemTime) -> bool {
        let Some(last) = self.auto_ranks.last_run else {
            return true;
        };
        let since = wall.duration_since(last).unwrap_or_default();
        since >= DAY + ROUND_WAIT
            || (since >= DAY && !self.daily_round_due_within(ROUND_WAIT, wall))
    }

    // Hypixel's API policy allows no timer to read the guild or its members, so the run reads only
    // the member list in the game and the coleweight places.
    pub(super) fn auto_ranks_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = self.rank_graces_tick();
        actions.extend(self.grace_notice_tick(now));
        for draft in self.previewed() {
            let missing = self.judge(&draft, now).places_missing;
            actions.extend(self.fetch_places(&missing, now));
        }
        if !self.settings.auto_ranks() {
            self.auto_ranks.running = false;
            return actions;
        }
        if self.guild_unconfirmed() {
            // The run that is on goes on after the list of a login, or starts again later.
            if self.guild_refusal().is_some() && std::mem::take(&mut self.auto_ranks.running) {
                self.run_ranks_again();
            }
            return actions;
        }
        let rules = self.auto_ranks.rules.clone();
        if !self.auto_ranks.running {
            let wall = self.wall_time(now);
            if !self.ranks_can_run() || !self.run_due(wall) {
                return actions;
            }
            self.auto_ranks.running = true;
            self.auto_ranks.last_run = Some(wall);
            self.auto_ranks.read_again.clear();
            self.places_run_started(wall);
            actions.push(Action::Save(Part::LastRankRun(Some(wall))));
            self.want_member_list(ListWanted::Fresh, now);
        }
        if self.member_list_reading() || self.member_list_finding() {
            return actions;
        }
        if let Some(rank) = self.needs_condition(&rules) {
            self.auto_ranks.running = false;
            let text = format!(
                "Automatic ranks skipped today's run. {rank} needs a condition. Set one on the \
                 Automatic ranks page."
            );
            actions.push(Action::alert(
                AlertKind::AutoRanksSkipped,
                alert(text, YELLOW),
            ));
            return actions;
        }
        let Some(at) = self.auto_ranks.run_since() else {
            return actions;
        };
        let mut judgement = self.judge(&rules, now);
        let mut outcomes = vec![];
        // A read can end at once, by a kept answer or in a long throttle. So the outcomes count
        // only when no read is missing and none of them asks for another one.
        while !judgement.blocked() {
            if judgement.places_missing.is_empty() {
                outcomes = self.rank_outcomes(&rules, &judgement.promotions, at, now);
                if !self.forget_places_of_demotions(&outcomes) {
                    break;
                }
                judgement = self.judge(&rules, now);
            }
            actions.extend(self.fetch_places(&judgement.places_missing, now));
            judgement = self.judge(&rules, now);
            if !judgement.places_missing.is_empty() {
                return actions;
            }
        }
        self.auto_ranks.running = false;
        if !judgement.complete() {
            // The next run is due a day after the last, so the stored time moves back.
            let again = (self.auto_ranks.last_run).and_then(|at| at.checked_sub(DAY - RUN_AGAIN));
            self.auto_ranks.last_run = again;
            actions.push(Action::Save(Part::LastRankRun(again)));
            if std::mem::replace(&mut self.auto_ranks.missed, true) {
                return actions;
            }
            let why = (judgement.waiting).unwrap_or("Hybridge couldn't look up every member.");
            let text =
                format!("Automatic ranks skipped this run. {why} It tries again in an hour.");
            actions.push(Action::alert(
                AlertKind::AutoRanksSkipped,
                alert(text, YELLOW),
            ));
            return actions;
        }
        self.auto_ranks.missed = false;
        actions.extend(self.places_checked(&judgement.places_failed));
        actions.extend(self.names_left_out(&judgement.left_out));
        (judgement.promotions)
            .retain(|promotion| self.promotion_on_its_way(promotion.uuid).is_none());
        actions.extend(self.promote(judgement.promotions, now));
        let (checked, waits_for) = self.apply_rank_outcomes(outcomes, at, now);
        actions.extend(checked);
        actions.extend(self.ranks_held(&rules, waits_for));
        actions
    }

    pub(super) fn run_ranks_again(&mut self) {
        if !self.auto_ranks.running {
            self.auto_ranks.last_run = None;
        }
    }

    // The confirmed rules take effect. None when they are the rules already.
    pub(super) fn confirm_rules(&mut self, draft: Vec<RankRule>) -> Option<Part> {
        if draft == self.auto_ranks.rules {
            return None;
        }
        self.auto_ranks.rules = draft;
        Some(Part::RankRules(self.auto_ranks.rules.clone()))
    }
}
