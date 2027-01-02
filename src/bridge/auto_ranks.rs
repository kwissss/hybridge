use std::collections::HashSet;
use std::time::{Duration, Instant, SystemTime};

use super::coleweight::Unread;
use super::disabled::{Feature, notice};
use super::global_places::PlaceRead;
use super::guild_ranks::{Place, Rank};
use super::held_demotions::HeldDemotions;
use super::rank_rule::{RankRule, has_conditions};
use super::rank_run::Run;
use super::requester::Caller;
use super::shown_name::ShownName;
use super::{Core, Mark, Part, PlayerUuid};

pub(super) const DAY: Duration = Duration::from_secs(86_400);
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

// A member whose place could not be read, and who stays at their rank.
pub(super) struct UnreadPlace {
    pub(super) uuid: PlayerUuid,
    pub(super) name: ShownName,
    pub(super) why: Unread,
}

// The promotions that the daily run gives by rules now, and what they still wait for.
#[derive(Default)]
pub(super) struct Judgement {
    pub(super) promotions: Vec<Promotion>,
    pub(super) held: Vec<(ShownName, Rank)>,
    // The members whose Coleweight place the rules read: everybody on the ladder while a rule asks
    // for a place.
    pub(super) places_wanted: usize,
    pub(super) places_missing: Vec<PlayerUuid>,
    pub(super) places_unread: Vec<UnreadPlace>,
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
    pub(super) fn blocked(&self) -> bool {
        self.waiting.is_some() || !self.unknown.is_empty()
    }
}

#[derive(Default)]
pub(super) struct AutoRanks {
    pub(super) rules: Vec<RankRule>,
    // When the last run started, or the time from which the next one is due in a day.
    pub(super) last_run: Option<SystemTime>,
    // None between two runs.
    pub(super) run: Option<Run>,
    // The last run missed data, and its alert went out.
    pub(super) missed: bool,
    // The last run had a failed read of a place, and its alert went out.
    pub(super) places_alerted: bool,
    // The members whom an alert named or counted because ninjune.dev has no Coleweight for them.
    pub(super) without_coleweight: HashSet<PlayerUuid>,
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
                    "while Coleweight is off on the Commands page."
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
                    PlaceRead::Unread(why) => {
                        let name = name.clone();
                        (judgement.places_unread).push(UnreadPlace { uuid, name, why });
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
        (judgement.places_unread).sort_by_key(|member| member.name.sort_key());
        judgement.left_out.sort_by_key(ShownName::sort_key);
        judgement
    }

    pub(super) fn ranks_can_run(&self) -> bool {
        self.auto_ranks.rules.len() > 1
            && self.can_run(Feature::AutoRanks)
            && self.connections.ready()
            && self.bridge_account.may_run_ranks()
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
