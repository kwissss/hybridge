use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime};

use super::answer_style::thousands;
use super::cards::{YELLOW, alert, escaped};
use super::commands::guild::SETRANK;
use super::directory::Player;
use super::disabled::Feature;
use super::guild_ranks::{Place, Rank};
use super::lookups::{Ask, Purpose};
use super::panel_pages::Area;
use super::runner::Owner;
use super::{Action, Core, Part, PlayerUuid};

const DAY: Duration = Duration::from_secs(86_400);
// As long as the lookups keep the guild data, so a fresh read would ask Hypixel nothing new.
const GUILD_FRESH: Duration = Duration::from_secs(3600);

const NO_KEY: &str = "Guild experience and SkyBlock levels need a Hypixel API key.";
const READING_LIST: &str = "Still reading the member list.";
const READING_GUILD: &str = "Still reading guild experience from the Hypixel API.";
const NO_GUILD: &str = "The Hypixel API didn't answer, so guild experience is missing.";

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
    pub(super) name: String,
    pub(super) from: Rank,
    pub(super) to: Rank,
    pub(super) rule: RankRule,
}

// The promotions that rules give now, and what they still wait for.
#[derive(Default)]
pub(super) struct Judgement {
    pub(super) promotions: Vec<Promotion>,
    // Each member whose SkyBlock level a rule asks for.
    pub(super) wanted: Vec<Player>,
    pub(super) known: usize,
    pub(super) waiting: Option<&'static str>,
    // The members of chosen ranks whose listed name is pending.
    pub(super) unknown: Vec<String>,
    // The members whom a days rule could move but who have no join date.
    pub(super) no_join_date: usize,
}

impl Judgement {
    pub(super) fn complete(&self) -> bool {
        self.waiting.is_none() && self.unknown.is_empty() && self.known == self.wanted.len()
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
    // The page's rules, which take effect only after the preview and an admin's Confirm.
    pub(super) draft: Vec<RankRule>,
    pub(super) preview: Option<Preview>,
    // Each member's SkyBlock level by UUID, with the time of Hypixel's answer.
    levels: HashMap<PlayerUuid, (u64, SystemTime)>,
    fetching: HashSet<PlayerUuid>,
    // Asked since the page opened or the run started, so a failed fetch waits for the next one.
    tried: HashSet<PlayerUuid>,
    running: bool,
}

impl AutoRanks {
    pub(super) fn new(rules: Vec<RankRule>, last_run: Option<SystemTime>) -> Self {
        AutoRanks {
            rules,
            last_run,
            ..AutoRanks::default()
        }
    }

    fn level(&self, uuid: PlayerUuid) -> Option<u64> {
        let (level, _) = self.levels.get(&uuid)?;
        (!self.fetching.contains(&uuid)).then_some(*level)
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
        self.ladder(rules)
            .into_iter()
            .skip(1)
            .filter(|rule| !reach.reaches_rank(&rule.rank))
            .map(|rule| {
                format!(
                    "Nobody can move up to {}, because it is not below the bridge account's rank.",
                    escaped(rule.rank.as_str())
                )
            })
            .collect()
    }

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
        let guild = match self.guild_data.guild() {
            Some(Ok(guild)) => Some(guild),
            _ if !experience_rule => None,
            Some(Err(_)) => {
                judgement.waiting = Some(NO_GUILD);
                None
            }
            None => {
                judgement.waiting = Some(READING_GUILD);
                None
            }
        };
        let wall = self.wall_time(now);
        let ranks = self.guild_ranks();
        let reach = self.rank_reach();
        let place = |rank: &Rank| ranks.place(rank);
        for member in self.listed_members() {
            let Some(from) = member.rank.and_then(place) else {
                continue;
            };
            let chosen = rules.iter().any(|rule| place(&rule.rank) == Some(from));
            let name = member.name.to_string();
            let Some(uuid) = member.uuid else {
                if chosen {
                    judgement.unknown.push(name);
                }
                continue;
            };
            if !chosen || self.bridge_account.is(uuid) {
                continue;
            }
            let higher: Vec<(Place, &RankRule)> = rules
                .iter()
                .filter_map(|rule| Some((place(&rule.rank)?, rule)))
                .filter(|&(to, rule)| to > from && reach.reaches(to) && has_conditions(rule))
                .collect();
            let mut level = None;
            if higher.iter().any(|(_, rule)| rule.level.is_some()) {
                judgement.wanted.push(Player {
                    uuid,
                    name: name.clone(),
                });
                level = self.auto_ranks.level(uuid);
                judgement.known += usize::from(level.is_some());
            }
            let experience = guild
                .and_then(|guild| guild.members.get(&uuid))
                .map(|member| member.experience);
            let days = self.join_dates.of(uuid).map(|date| {
                wall.duration_since(date.joined)
                    .unwrap_or_default()
                    .as_secs()
                    / DAY.as_secs()
            });
            if days.is_none() && higher.iter().any(|(_, rule)| rule.days.is_some()) {
                judgement.no_join_date += 1;
            }
            let best = higher
                .into_iter()
                .filter(|(_, rule)| rule.meets(experience, days, level))
                .max_by_key(|&(to, _)| to);
            if let Some((to, rule)) = best {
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
            .sort_by_key(|promotion| promotion.name.to_ascii_lowercase());
        judgement
    }

    // Hypixel's API policy limits a regular check of the guild's members, so the run comes once
    // a day, and levels refresh only while a rule asks for them.
    pub(super) fn auto_ranks_tick(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        if self.panel_shows(Area::AutoRanks) {
            let draft = self.auto_ranks.draft.clone();
            actions.extend(self.fetch_levels(&draft, now));
        }
        if !self.settings.auto_ranks() {
            self.auto_ranks.running = false;
            return actions;
        }
        let rules = self.auto_ranks.rules.clone();
        if !self.auto_ranks.running {
            let wall = self.wall_time(now);
            let due = rules.len() > 1
                && self.can_run(Feature::AutoRanks)
                && self.connections.ready()
                && self.bridge_account.name().is_some()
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
            let fresh = self.guild_data.last().is_some_and(|read| {
                read.guild.is_ok() && now.duration_since(read.at) < GUILD_FRESH
            });
            if !fresh {
                actions.extend(self.read_guild_data(now));
            }
        }
        if self.guild_data.reading() {
            return actions;
        }
        actions.extend(self.fetch_levels(&rules, now));
        if !self.auto_ranks.fetching.is_empty() || self.member_list_finding() {
            return actions;
        }
        self.auto_ranks.running = false;
        if let Some(rank) = self.needs_condition(&rules) {
            let text = format!(
                "Automatic ranks skipped today's run. {rank} needs a condition. Set one on the \
                 Automatic ranks page."
            );
            actions.push(Action::alert(alert(text, YELLOW)));
            return actions;
        }
        let judgement = self.judge(&rules, now);
        if !judgement.complete() {
            let why = match judgement.waiting {
                Some(why) => why,
                None if !judgement.unknown.is_empty() => "Hybridge couldn't look up every member.",
                None => "Hypixel didn't send every SkyBlock level.",
            };
            let text = format!("Automatic ranks skipped today's run. {why}");
            actions.push(Action::alert(alert(text, YELLOW)));
            return actions;
        }
        for promotion in judgement.promotions {
            let reason = format!(
                "From {} to {}, whose rule asks for {}.",
                promotion.from,
                promotion.to,
                promotion.rule.conditions().join(" and ")
            );
            let owner = Owner::Audit {
                titles: ("Automatic rank", "Member promoted"),
                player: promotion.name.clone(),
                uuid: Some(promotion.uuid),
                reason,
            };
            let feature = Some(Feature::AutoRanks);
            self.run_on_own(
                &SETRANK,
                &promotion.name,
                promotion.to.as_str(),
                owner,
                feature,
            );
        }
        actions
    }

    pub(super) fn run_ranks_again(&mut self) {
        if !self.auto_ranks.running {
            self.auto_ranks.last_run = None;
        }
    }

    // The confirmed rules take effect, and while automatic ranks are on, a run starts at once.
    pub(super) fn confirm_rules(&mut self) -> Action {
        self.auto_ranks.rules = self.auto_ranks.draft.clone();
        self.auto_ranks.preview = None;
        if self.settings.auto_ranks() && !self.auto_ranks.running {
            self.auto_ranks.last_run = None;
        }
        Action::Save(Part::RankRules(self.auto_ranks.rules.clone()))
    }

    // The UUIDs and the SkyBlock levels that the rules need and nobody asked for yet.
    fn fetch_levels(&mut self, rules: &[RankRule], now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let Judgement { wanted, .. } = self.judge(rules, now);
        let mut actions = Vec::new();
        for Player { uuid, name } in wanted {
            let ranks = &self.auto_ranks;
            let fresh = ranks
                .levels
                .get(&uuid)
                .is_some_and(|(_, at)| wall.duration_since(*at).unwrap_or_default() < DAY);
            if fresh || ranks.fetching.contains(&uuid) || ranks.tried.contains(&uuid) {
                continue;
            }
            self.auto_ranks.tried.insert(uuid);
            actions.extend(self.fetch_level(uuid, name, now));
        }
        actions
    }

    fn fetch_level(&mut self, uuid: PlayerUuid, name: String, now: Instant) -> Vec<Action> {
        self.auto_ranks.fetching.insert(uuid);
        let ask = Ask {
            requester: None,
            player: name.clone(),
            purpose: Purpose::AutoRank(uuid),
        };
        let outcomes = self.lookups.uuid_found(ask, Ok(Player { uuid, name }), now);
        self.lookup_outcomes(outcomes, now)
    }

    // None when Hypixel did not answer.
    pub(super) fn rank_level_found(&mut self, uuid: PlayerUuid, level: Option<u64>, now: Instant) {
        self.auto_ranks.fetching.remove(&uuid);
        if let Some(level) = level {
            let wall = self.wall_time(now);
            self.auto_ranks.levels.insert(uuid, (level, wall));
        }
    }

    // A new member's level is ready for the next run.
    pub(super) fn auto_ranks_joined(&mut self, uuid: PlayerUuid, now: Instant) -> Vec<Action> {
        let level_rule = self
            .auto_ranks
            .rules
            .iter()
            .any(|rule| rule.level.is_some());
        if !self.settings.auto_ranks() || !level_rule || !self.settings.lookups() {
            return vec![];
        }
        let name = self.shown_name(&uuid).to_string();
        self.fetch_level(uuid, name, now)
    }
}
