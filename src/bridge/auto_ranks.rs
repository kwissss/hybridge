use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use super::answer_style::thousands;
use super::audit_entries::OwnAudited;
use super::cards::{YELLOW, alert};
use super::commands::Definition;
use super::commands::guild::{self, LineError, Reply, SETRANK};
use super::disabled::{Feature, notice};
use super::guild_data::GuildDataState;
use super::guild_ranks::{Place, Rank};
use super::hypixel_answers::Asked;
use super::in_game::GameLine;
use super::runner::{EntryCommand, Outcome};
use super::send_queue::LineId;
use super::shown_name::ShownName;
use super::{Action, AlertKind, Core, Mark, Part, PlayerUuid, SkyBlockLevel};

pub(super) const DAY: Duration = Duration::from_secs(86_400);
// As long as the lookups keep the guild data, so a fresh read would ask Hypixel nothing new.
const GUILD_FRESH: Duration = Duration::from_secs(3600);
// A run that missed data runs again after this long, instead of a day.
const RUN_AGAIN: Duration = Duration::from_secs(3600);

const NO_KEY: &str = "Guild experience and SkyBlock levels need a Hypixel API key.";
const READING_LIST: &str = "Still reading the member list.";

// A guild rank on the ladder of automatic ranks, with the conditions to reach it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RankRule {
    pub rank: Rank,
    // The least guild experience in the 7 days that Hypixel keeps.
    pub experience: Option<u32>,
    pub days: Option<u32>,
    pub level: Option<u32>,
}

impl RankRule {
    pub(super) fn conditions(&self) -> Vec<String> {
        let experience = self
            .experience
            .map(|least| format!("{} guild experience in 7 days", thousands(u64::from(least))));
        let days = self.days.map(|days| match days {
            1 => "1 day in the guild".to_string(),
            days => format!("{days} days in the guild"),
        });
        let level = self.level.map(|level| format!("SkyBlock level {level}"));
        [experience, days, level].into_iter().flatten().collect()
    }

    fn meets(&self, experience: Option<u64>, days: Option<u64>, level: Option<u64>) -> bool {
        let at_least = |least: Option<u32>, value: Option<u64>| {
            least.is_none_or(|least| value.is_some_and(|value| value >= u64::from(least)))
        };
        at_least(self.experience, experience)
            && at_least(self.days, days)
            && at_least(self.level, level)
    }
}

pub(super) struct Promotion {
    pub(super) uuid: PlayerUuid,
    pub(super) name: ShownName,
    pub(super) from: Rank,
    pub(super) to: Rank,
    pub(super) rule: RankRule,
}

// An officer can give the member another rank while the promotion is out, and the line of that is
// not the answer.
struct AutoPromotion {
    entry: OwnAudited,
    to: Rank,
}

impl EntryCommand for AutoPromotion {
    fn definition(&self) -> &'static Definition {
        self.entry.definition
    }

    fn player(&self) -> &str {
        &self.entry.player
    }

    fn succeeded(&self, reply: &Reply) -> bool {
        (guild::of(self.entry.definition).succeeded)(reply)
            && reply.line.ends_with(&format!(" to {}", self.to.as_str()))
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        Box::new(self.entry).answered(core, outcome, now)
    }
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
    pub(super) experience: Option<u64>,
    pub(super) days: Option<u64>,
    pub(super) level: Option<u64>,
}

impl<'a> Prospects<'a> {
    pub(super) fn want_level(&self) -> bool {
        self.higher.iter().any(|(_, rule)| rule.level.is_some())
    }

    pub(super) fn next(&self) -> Option<&'a RankRule> {
        let next = self.higher.iter().min_by_key(|&&(to, _)| to);
        next.map(|&(_, rule)| rule)
    }

    // The highest rank whose conditions the member meets, which a run gives.
    fn best(&self) -> Option<(Place, &'a RankRule)> {
        (self.higher.iter().copied())
            .filter(|(_, rule)| rule.meets(self.experience, self.days, self.level))
            .max_by_key(|&(to, _)| to)
    }
}

// The promotions that rules give now, and what they still wait for.
#[derive(Default)]
pub(super) struct Judgement {
    pub(super) promotions: Vec<Promotion>,
    pub(super) held: Vec<(ShownName, Rank)>,
    // Each member whose SkyBlock level a rule asks for.
    pub(super) wanted: Vec<PlayerUuid>,
    pub(super) known: usize,
    pub(super) waiting: Option<&'static str>,
    // The members of chosen ranks whose listed name is pending.
    pub(super) unknown: Vec<String>,
    // The members whom a days rule could move but who have no join date.
    pub(super) no_join_date: usize,
    // When the last good read of the guild data was, while the reads since failed.
    pub(super) old_guild_data: Option<SystemTime>,
}

impl Judgement {
    pub(super) fn complete(&self) -> bool {
        !self.blocked() && self.known == self.wanted.len()
    }

    // Something other than a SkyBlock level is missing. A run reads the levels itself.
    fn blocked(&self) -> bool {
        self.waiting.is_some() || !self.unknown.is_empty()
    }
}

// The promotions of the page's rules, while the preview shows.
pub(super) struct Preview {
    pub(super) page: usize,
    // When the admin pressed Save, which counts the days in the guild.
    pub(super) at: Instant,
    // The rank that became the start on Save, if Save removed its conditions.
    pub(super) new_start: Option<Rank>,
}

#[derive(Default)]
pub(super) struct AutoRanks {
    pub(super) rules: Vec<RankRule>,
    last_run: Option<SystemTime>,
    // Each member's SkyBlock level by UUID.
    pub(super) levels: HashMap<PlayerUuid, SkyBlockLevel>,
    pub(super) fetching: HashSet<PlayerUuid>,
    // The members whom somebody demoted since their last promotion.
    pub(super) holds: HashSet<PlayerUuid>,
    // The line of each promotion of the last run, which can still wait in the send queue.
    pub(super) promoting: HashMap<PlayerUuid, LineId>,
    // Asked since the page opened or the run started, so a failed fetch waits for the next one.
    pub(super) tried: HashSet<PlayerUuid>,
    running: bool,
    // The last run missed data, and its alert went out.
    missed: bool,
}

impl AutoRanks {
    pub(super) fn new(
        rules: Vec<RankRule>,
        last_run: Option<SystemTime>,
        levels: Vec<SkyBlockLevel>,
        holds: Vec<PlayerUuid>,
    ) -> Self {
        AutoRanks {
            rules,
            last_run,
            levels: (levels.into_iter()).map(|row| (row.uuid, row)).collect(),
            holds: holds.into_iter().collect(),
            ..AutoRanks::default()
        }
    }

    fn level(&self, uuid: PlayerUuid) -> Option<u64> {
        let row = self.levels.get(&uuid)?;
        (!self.fetching.contains(&uuid)).then_some(row.level)
    }

    pub(super) fn retry_levels(&mut self) {
        self.tried.clear();
    }
}

pub(super) fn has_conditions(rule: &RankRule) -> bool {
    rule.experience.is_some() || rule.days.is_some() || rule.level.is_some()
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

    // The lowest rank above the start without a condition, which keeps the rules from use.
    pub(super) fn needs_condition(&self, rules: &[RankRule]) -> Option<Rank> {
        let ladder = self.ladder(rules);
        let rule = ladder
            .into_iter()
            .skip(1)
            .find(|rule| !has_conditions(rule))?;
        Some(rule.rank.clone())
    }

    // A problem for each rank above the start that the bridge account can't give.
    pub(super) fn out_of_reach(&self, rules: &[RankRule]) -> Vec<String> {
        let reach = self.rank_reach();
        if reach.account().is_none() {
            return Vec::new();
        }
        let warning = self.mark(Mark::Warning);
        self.ladder(rules)
            .into_iter()
            .skip(1)
            .filter(|rule| !reach.reaches_rank(&rule.rank))
            .map(|rule| {
                notice(
                    &warning,
                    &format!("Nobody can move up to {}", rule.rank),
                    "because it is not below the bridge account's rank.",
                )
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
        if self.auto_ranks.holds.contains(&uuid) {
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
            experience: facts.experience,
            days: facts.days_in_guild(self.wall_time(now)),
            level: self.auto_ranks.level(uuid),
        }))
    }

    // Officers demote by hand, so the rules only promote. The rules decide the ranks here, so no
    // officer's rank limit applies, only the rank reach.
    pub(super) fn judge(&self, rules: &[RankRule], now: Instant) -> Judgement {
        let mut judgement = Judgement::default();
        let experience_rule = rules.iter().any(|rule| rule.experience.is_some());
        if (experience_rule || rules.iter().any(|rule| rule.level.is_some()))
            && !self.settings.lookups()
        {
            judgement.waiting = Some(NO_KEY);
            return judgement;
        }
        if !self.member_list_known() {
            judgement.waiting = Some(READING_LIST);
            return judgement;
        }
        if experience_rule {
            let state = self.guild_data.state();
            judgement.waiting = state.waiting_for_run(now);
            if let GuildDataState::Old(at) = state
                && judgement.waiting.is_none()
            {
                judgement.old_guild_data = Some(self.wall_time(at));
            }
        }
        let ranks = self.guild_ranks();
        let place = |rank: &Rank| ranks.place(rank);
        for member in self.listed_members() {
            let Some(from) = member.rank.and_then(place) else {
                continue;
            };
            let name = member.name;
            let Some(uuid) = member.uuid else {
                if rules.iter().any(|rule| place(&rule.rank) == Some(from)) {
                    judgement.unknown.push(name.plain().to_string());
                }
                continue;
            };
            let prospects = match self.climb(rules, uuid, now) {
                None | Some(Climb::Unchanged) => continue,
                Some(Climb::Held) => {
                    judgement.held.push((name, ranks.rank(from).clone()));
                    continue;
                }
                Some(Climb::Rises(prospects)) => prospects,
            };
            if prospects.want_level() {
                judgement.wanted.push(uuid);
                judgement.known += usize::from(prospects.level.is_some());
            }
            if prospects.days.is_none()
                && (prospects.higher.iter()).any(|(_, rule)| rule.days.is_some())
            {
                judgement.no_join_date += 1;
            }
            if let Some((to, rule)) = prospects.best() {
                judgement.promotions.push(Promotion {
                    uuid,
                    name,
                    from: ranks.rank(from).clone(),
                    to: ranks.rank(to).clone(),
                    rule: rule.clone(),
                });
            }
        }
        judgement
            .promotions
            .sort_by_key(|promotion| promotion.name.sort_key());
        judgement.held.sort_by_key(|(name, _)| name.sort_key());
        judgement
    }

    fn ranks_can_run(&self) -> bool {
        self.auto_ranks.rules.len() > 1
            && self.can_run(Feature::AutoRanks)
            && self.connections.ready()
            && self.bridge_account.may_run_ranks()
    }

    fn promotion_line(&self, promotion: &Promotion) -> Result<GameLine, LineError> {
        self.guild_line(&SETRANK, promotion.name.plain(), promotion.to.as_str())
    }

    // The rank that a run would give the member now.
    pub(super) fn rank_of_run(&self, uuid: PlayerUuid, now: Instant) -> Option<Rank> {
        let rules = &self.auto_ranks.rules;
        if !self.ranks_can_run() || self.needs_condition(rules).is_some() {
            return None;
        }
        let judgement = self.judge(rules, now);
        if judgement.blocked() {
            return None;
        }
        let mut promotions = judgement.promotions.into_iter();
        let promotion = promotions.find(|promotion| promotion.uuid == uuid)?;
        self.promotion_line(&promotion).ok()?;
        Some(promotion.to)
    }

    // Hypixel's API policy limits a regular check of the guild's members, so the run comes once
    // a day, and levels refresh only while a rule asks for them.
    pub(super) fn auto_ranks_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for draft in self.drafts() {
            actions.extend(self.fetch_levels(&draft, Asked::BySomebody, now));
        }
        if !self.settings.auto_ranks() {
            self.auto_ranks.running = false;
            return actions;
        }
        let rules = self.auto_ranks.rules.clone();
        if !self.auto_ranks.running {
            let wall = self.wall_time(now);
            let due = self.ranks_can_run()
                && self
                    .auto_ranks
                    .last_run
                    .is_none_or(|at| wall.duration_since(at).unwrap_or_default() >= DAY);
            if !due {
                return actions;
            }
            self.auto_ranks.running = true;
            self.auto_ranks.last_run = Some(wall);
            self.auto_ranks.tried.clear();
            actions.push(Action::Save(Part::LastRankRun(Some(wall))));
            let fresh = (self.guild_data.last())
                .is_some_and(|read| now.duration_since(read.at) < GUILD_FRESH);
            // Hypixel's API policy limits the reads of the guild data, so a run after a missed
            // one reads only what it missed.
            let again = self.auto_ranks.missed && self.guild_data.good_for_run(now);
            if !fresh && !again {
                actions.extend(self.read_guild_data(Asked::InBackground, now));
            }
        }
        if self.guild_data.reading() {
            return actions;
        }
        actions.extend(self.fetch_levels(&rules, Asked::InBackground, now));
        if !self.auto_ranks.fetching.is_empty() || self.member_list_finding() {
            return actions;
        }
        self.auto_ranks.running = false;
        if let Some(rank) = self.needs_condition(&rules) {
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
        let judgement = self.judge(&rules, now);
        if !judgement.complete() {
            // The next run is due a day after the last, so the stored time moves back.
            let again = (self.auto_ranks.last_run).and_then(|at| at.checked_sub(DAY - RUN_AGAIN));
            self.auto_ranks.last_run = again;
            actions.push(Action::Save(Part::LastRankRun(again)));
            if std::mem::replace(&mut self.auto_ranks.missed, true) {
                return actions;
            }
            let why = match judgement.waiting {
                Some(why) => why,
                None if !judgement.unknown.is_empty() => "Hybridge couldn't look up every member.",
                None => "Hypixel didn't send every SkyBlock level.",
            };
            let text =
                format!("Automatic ranks skipped this run. {why} It tries again in an hour.");
            actions.push(Action::alert(
                AlertKind::AutoRanksSkipped,
                alert(text, YELLOW),
            ));
            return actions;
        }
        self.auto_ranks.missed = false;
        self.auto_ranks.promoting.clear();
        for promotion in judgement.promotions {
            let reason = format!(
                "From {} to {}, whose rule asks for {}.",
                promotion.from,
                promotion.to,
                promotion.rule.conditions().join(" and ")
            );
            let line = self.promotion_line(&promotion);
            let entry = OwnAudited {
                definition: &SETRANK,
                titles: ("Automatic rank", "Member promoted"),
                player: promotion.name.plain().to_string(),
                uuid: Some(promotion.uuid),
                reason,
            };
            let promote = AutoPromotion {
                entry,
                to: promotion.to,
            };
            match line {
                Ok(line) => {
                    let queued = self.run_in_game(line, promote);
                    self.auto_ranks.promoting.insert(promotion.uuid, queued);
                }
                refused => actions.extend(self.run_or_fail(refused, promote, now)),
            }
        }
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
