use std::time::Instant;

use super::guild::cannot_tell;
use super::list::NOT_READ;
use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::auto_rank_checks::ReadValues;
use crate::bridge::auto_ranks::Climb;
use crate::bridge::cards::{GREEN, RED, hypixel_read};
use crate::bridge::coleweight::{OwnWeight, Reading, meets_place};
use crate::bridge::directory::Player;
use crate::bridge::fetches::{Fetch, unavailable};
use crate::bridge::hypixel_answers::Asked;
use crate::bridge::member_list::Membership;
use crate::bridge::player_api::ActiveProfiles;
use crate::bridge::questions::{PlayerRead, Question};
use crate::bridge::requester::Caller;
use crate::bridge::{Action, Card, Cause, CommandAnswer, Core, Mark, PlayerUuid, Requester};

pub const NEXT_RANK: Definition = Definition {
    aliases: &["nr"],
    other_names: &["rank", "rankcheck"],
    category: Some(Category::Guild),
    arguments: &[OPTIONAL_PLAYER],
    ..Definition::new(
        "nextrank",
        "Next rank",
        "Show what a guild member needs for the next rank, and promote them when they have it",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Answer(next_rank),
    )
};

const OFF: &str = "Officers give the ranks in this guild.";
const NO_KEY: &str =
    "Automatic ranks need a Hypixel key. The person who hosts the bridge can set one.";

// Such as a member who joined after the read.
const NOT_IN_GUILD_DATA: &str = "Hypixel's guild data doesn't have this player. Try again later.";

#[derive(Default)]
pub(in crate::bridge) struct NextRanks {
    // The questions that wait for the names of the guild's ranks, which say what else to read.
    unplaced: Vec<(Requester, Player, Caller)>,
    // The answers that still wait for a read.
    asking: Vec<PendingAnswer>,
}

struct PendingAnswer {
    requester: Requester,
    player: Player,
    by: Caller,
    level_waits: bool,
    // When Hypixel gave the profile. None without a read, or after a failed one.
    profile_at: Option<Instant>,
    guild_waits: bool,
    place_waits: bool,
    leaderboard_waits: bool,
    read: ReadValues,
    sources: Sources,
}

// What the reads gave, for the card, which says why a value is missing.
pub(super) struct Sources {
    // The level in it is None without a SkyBlock profile.
    pub(super) level: Result<Option<u64>, String>,
    // Why the guild data does not have the member.
    pub(super) no_guild_data: String,
    // The Coleweight, once the service answered.
    pub(super) reading: Option<Reading>,
    // The Coleweight that the member still needs for the place of the next rank.
    pub(super) missing: Option<f64>,
}

fn next_rank(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if !core.settings.auto_ranks() {
        return core.next_rank_text(invocation.requester, OFF);
    }
    if !core.settings.lookups() {
        return core.next_rank_refusal(invocation.requester, NO_KEY.into(), NO_KEY);
    }
    let command = PlayerCommand::NextRank(invocation.caller.clone());
    core.start_player_command(&NEXT_RANK, invocation, command, false, now)
}

impl Core {
    pub(super) fn next_rank_of(
        &mut self,
        requester: Requester,
        player: Player,
        by: Caller,
        now: Instant,
    ) -> Vec<Action> {
        let rules = &self.auto_ranks.rules;
        let rises = matches!(self.climb(rules, player.uuid, now), Some(Climb::Rises(_)));
        if rises
            && self.membership(player.uuid) == Membership::In
            && self.unplaced(rules).next().is_some()
            && self.may_ask_guild_data(now)
        {
            let cause = Cause::command(&NEXT_RANK, &by);
            self.next_ranks.unplaced.push((requester, player, by));
            return self.ask_guild_data(Asked::BySomebody, cause, now);
        }
        self.next_rank_reads(requester, player, by, now)
    }

    fn next_rank_reads(
        &mut self,
        requester: Requester,
        player: Player,
        by: Caller,
        now: Instant,
    ) -> Vec<Action> {
        let uuid = player.uuid;
        let (level, guild, place) = match self.climb(&self.auto_ranks.rules, uuid, now) {
            Some(Climb::Rises(prospects)) if self.membership(uuid) == Membership::In => (
                prospects.want_level(),
                (prospects.want_experience() || prospects.want_join_date())
                    && self.may_ask_guild_data(now),
                prospects.want_place() && self.settings.coleweight(),
            ),
            _ => (false, false, false),
        };
        let cause = Cause::command(&NEXT_RANK, &by);
        self.next_ranks.asking.push(PendingAnswer {
            requester,
            player,
            by,
            level_waits: level,
            profile_at: None,
            guild_waits: guild,
            place_waits: place,
            leaderboard_waits: false,
            read: ReadValues::default(),
            // A read that the pause after a failed one holds back did not give its value either.
            sources: Sources {
                level: Err(unavailable(&Fetch::Profiles(uuid))),
                no_guild_data: (self.guild_data.failure())
                    .map_or_else(|| unavailable(&Fetch::Guild(uuid)), String::from),
                reading: None,
                missing: None,
            },
        });
        let mut actions = Vec::new();
        if level {
            actions.extend(self.ask_hypixel(Question::Profile(uuid), cause.clone(), now));
        }
        if guild {
            actions.extend(self.ask_guild_data(Asked::BySomebody, cause, now));
        }
        if place {
            actions.extend(self.ask_coleweight(uuid, now));
        }
        actions.extend(self.next_ranks_ready(now));
        actions
    }

    pub(in crate::bridge) fn next_rank_profile(
        &mut self,
        uuid: PlayerUuid,
        read: &PlayerRead<Option<ActiveProfiles>>,
        now: Instant,
    ) -> Vec<Action> {
        for asked in &mut self.next_ranks.asking {
            if asked.player.uuid == uuid && std::mem::take(&mut asked.level_waits) {
                let level = (read.as_ref())
                    .map(|read| read.found.as_ref().map(|found| found.best().level))
                    .map_err(|failed| failed.text.clone());
                // A player without a SkyBlock profile has level 0.
                asked.read.level = level.as_ref().ok().map(|level| level.unwrap_or(0));
                asked.sources.level = level;
                asked.profile_at = read.as_ref().ok().map(|read| read.at);
            }
        }
        self.next_ranks_ready(now)
    }

    // The read of the guild data ended, with the reason when it gave none.
    pub(in crate::bridge) fn next_rank_guild(
        &mut self,
        failed: Option<String>,
        now: Instant,
    ) -> Vec<Action> {
        for asked in &mut self.next_ranks.asking {
            if std::mem::take(&mut asked.guild_waits) {
                if failed.is_none() {
                    asked.read.experience =
                        (self.guild_data.member(asked.player.uuid)).map(|member| member.experience);
                }
                asked.sources.no_guild_data =
                    failed.clone().unwrap_or_else(|| NOT_IN_GUILD_DATA.into());
            }
        }
        let mut actions = self.next_ranks_ready(now);
        for (requester, player, by) in std::mem::take(&mut self.next_ranks.unplaced) {
            actions.extend(self.next_rank_reads(requester, player, by, now));
        }
        actions
    }

    pub(in crate::bridge) fn next_rank_place(
        &mut self,
        uuid: PlayerUuid,
        reading: &Reading,
        now: Instant,
    ) -> Vec<Action> {
        let mut waited = false;
        for asked in &mut self.next_ranks.asking {
            if asked.player.uuid == uuid && std::mem::take(&mut asked.place_waits) {
                waited = true;
                asked.read.place = reading.place();
                asked.sources.reading = Some(reading.clone());
            }
        }
        if waited && self.membership(uuid) == Membership::In {
            self.rank_place_changed(uuid, reading, now);
        }
        self.next_ranks_ready(now)
    }

    pub(in crate::bridge) fn next_rank_leaderboard(&mut self, now: Instant) -> Vec<Action> {
        for asked in &mut self.next_ranks.asking {
            asked.leaderboard_waits = false;
        }
        self.next_ranks_ready(now)
    }

    // Answers whoever waits for nothing more. The leaderboard comes last, because only a member
    // who misses the place needs it.
    fn next_ranks_ready(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        while let Some(at) = (self.next_ranks.asking.iter()).position(|asked| {
            !asked.level_waits
                && !asked.guild_waits
                && !asked.place_waits
                && !asked.leaderboard_waits
        }) {
            let mut asked = self.next_ranks.asking.remove(at);
            let gap = self.place_gap(&asked, now);
            if gap.is_some()
                && let Some(read) = self.ask_leaderboard(now)
            {
                self.next_ranks.asking.push(PendingAnswer {
                    leaderboard_waits: true,
                    ..asked
                });
                actions.extend(read);
                continue;
            }
            asked.sources.missing =
                gap.and_then(|(own, place)| self.missing_coleweight(own, place, now));
            actions.extend(self.next_rank_answer(asked, now));
        }
        actions
    }

    // The member's weight, and the place of the next rank that the member misses. None too when that
    // weight isn't known, so the leaderboard is not read for nothing.
    fn place_gap(&self, asked: &PendingAnswer, now: Instant) -> Option<(OwnWeight, u32)> {
        let Some(Reading::Good(read)) = &asked.sources.reading else {
            return None;
        };
        let rules = &self.auto_ranks.rules;
        let Some(Climb::Rises(prospects)) = self.climb(rules, asked.player.uuid, now) else {
            return None;
        };
        let lowest = prospects.next()?.global_place?;
        if meets_place(Some(read.place), lowest) {
            return None;
        }
        Some((read.own_weight()?, lowest))
    }

    fn next_rank_answer(&mut self, asked: PendingAnswer, now: Instant) -> Vec<Action> {
        let PendingAnswer {
            requester,
            player: Player { uuid, name },
            by,
            read,
            sources,
            profile_at,
            ..
        } = asked;
        if !self.settings.auto_ranks() {
            return self.next_rank_text(requester, OFF);
        }
        let failure: Option<fn(&str) -> String> = match self.membership(uuid) {
            Membership::Unknown => Some(|_| NOT_READ.into()),
            Membership::MaybeRenamed => Some(|name| cannot_tell(name)),
            Membership::Outside => Some(|name| format!("{name} isn't in the guild.")),
            Membership::In if self.listed_rank(uuid).is_none() => {
                Some(|name| format!("{name}'s guild rank is not known yet. Try again in a minute."))
            }
            Membership::In => None,
        };
        if let Some(text) = failure {
            let card = text(&format!("**{name}**"));
            return self.next_rank_refusal(requester, text(name.plain()), &card);
        }
        let (given, mut actions) = self.promote_checked(uuid, &read, by, now);
        let (line, text) = self.next_rank_forms(uuid, &name, &read, given, &sources, now);
        let mut sections = vec![text];
        if let Some(age) = profile_at.and_then(|at| self.data_age(at, now)) {
            sections.push(format!("-# {}", hypixel_read(age.read_at)));
        }
        let card = Card::in_depth(GREEN, Some(uuid), sections, Vec::new());
        actions.extend(self.answer(requester, CommandAnswer::new(line, card)));
        actions
    }

    fn next_rank_text(&mut self, requester: Requester, text: &str) -> Vec<Action> {
        let card = Card::new(GREEN, None, vec![text.into()], Vec::new());
        self.answer(requester, CommandAnswer::new(text.into(), card))
    }

    fn next_rank_refusal(&mut self, requester: Requester, line: String, text: &str) -> Vec<Action> {
        let text = format!("{} {text}", self.mark(Mark::Error));
        let card = Card::new(RED, None, vec![text], Vec::new());
        self.answer(requester, CommandAnswer::new(line, card))
    }
}
