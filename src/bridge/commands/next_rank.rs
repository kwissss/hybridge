use std::time::Instant;

use super::list::NOT_READ;
use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::answer_style::decimals;
use crate::bridge::auto_rank_checks::ReadValues;
use crate::bridge::auto_ranks::Climb;
use crate::bridge::cards::{GREEN, hypixel_read};
use crate::bridge::coleweight::{OwnWeight, Reading, meets_place};
use crate::bridge::directory::Player;
use crate::bridge::hypixel_answers::Asked;
use crate::bridge::lookups::{Question, Read};
use crate::bridge::member_list::Membership;
use crate::bridge::player_api::ActiveProfiles;
use crate::bridge::requester::Caller;
use crate::bridge::{Action, Card, Cause, CommandAnswer, Core, PlayerUuid, Requester};

pub const NEXT_RANK: Definition = Definition {
    aliases: &["nr"],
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
const NO_KEY: &str = "Automatic ranks need a Hypixel key. Ask an admin to set one.";

// A player without a SkyBlock profile has level 0.
fn level_of(read: &Result<Read<Option<ActiveProfiles>>, String>) -> Option<u64> {
    let read = read.as_ref().ok()?;
    Some(
        read.found
            .as_ref()
            .map_or(0, |profiles| profiles.best().level),
    )
}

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
    // The coleweight, once the service answered.
    reading: Option<Reading>,
}

fn next_rank(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if !core.settings.auto_ranks() {
        return core.next_rank_text(invocation.requester, OFF);
    }
    if !core.settings.lookups() {
        return core.lookup_failure(&NEXT_RANK, invocation.requester, NO_KEY.into());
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
            reading: None,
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
        read: &Result<Read<Option<ActiveProfiles>>, String>,
        now: Instant,
    ) -> Vec<Action> {
        for asked in &mut self.next_ranks.asking {
            if asked.player.uuid == uuid && std::mem::take(&mut asked.level_waits) {
                asked.read.level = level_of(read);
                asked.profile_at = read.as_ref().ok().map(|read| read.at);
            }
        }
        self.next_ranks_ready(now)
    }

    // The read of the guild data ended.
    pub(in crate::bridge) fn next_rank_guild(&mut self, good: bool, now: Instant) -> Vec<Action> {
        for asked in &mut self.next_ranks.asking {
            if std::mem::take(&mut asked.guild_waits) && good {
                asked.read.experience =
                    (self.guild_data.member(asked.player.uuid)).map(|member| member.experience);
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
                asked.reading = Some(reading.clone());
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
            let asked = self.next_ranks.asking.remove(at);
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
            let detail = match &asked.reading {
                _ if !self.settings.coleweight() => Some(", coleweight is off".into()),
                Some(Reading::Hidden) => Some(", SkyBlock API hidden".into()),
                _ => gap
                    .and_then(|(own, place)| self.missing_coleweight(own, place, now))
                    .map(|missing| format!(" and {} more coleweight", decimals(missing))),
            };
            actions.extend(self.next_rank_answer(asked, detail, now));
        }
        actions
    }

    // The member's weight, and the place of the next rank that the member misses. None too when that
    // weight isn't known, so the leaderboard is not read for nothing.
    fn place_gap(&self, asked: &PendingAnswer, now: Instant) -> Option<(OwnWeight, u32)> {
        let Some(Reading::Good(read)) = &asked.reading else {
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

    fn next_rank_answer(
        &mut self,
        asked: PendingAnswer,
        place_detail: Option<String>,
        now: Instant,
    ) -> Vec<Action> {
        let PendingAnswer {
            requester,
            player: Player { uuid, name },
            by,
            read,
            profile_at,
            ..
        } = asked;
        if !self.settings.auto_ranks() {
            return self.next_rank_text(requester, OFF);
        }
        let plain = name.plain();
        let failure = match self.membership(uuid) {
            Membership::Unknown => Some(NOT_READ.to_string()),
            // The list can still show the player under an old name.
            Membership::Outside if self.sure_membership(uuid) == Membership::Unknown => {
                Some(format!(
                    "Hybridge can't tell yet whether {plain} is in the guild. Try again after \
                     their next login to Hypixel."
                ))
            }
            Membership::Outside => Some(format!("{plain} isn't in the guild.")),
            Membership::In if self.listed_rank(uuid).is_none() => Some(format!(
                "{plain}'s guild rank is not known yet. Try again in a minute."
            )),
            Membership::In => None,
        };
        if let Some(text) = failure {
            return self.lookup_failure(&NEXT_RANK, requester, text);
        }
        let (given, mut actions) = self.promote_checked(uuid, &read, by, now);
        let (line, text) = self.next_rank_forms(uuid, &name, &read, given, place_detail, now);
        let mut text = format!("**{}**\n{text}", NEXT_RANK.title);
        if let Some(at) = profile_at.and_then(|at| self.old_read(at, now)) {
            text.push_str(&format!("\n-# {}", hypixel_read(at)));
        }
        let card = Card::in_depth(GREEN, Some(uuid), vec![text], Vec::new());
        actions.extend(self.answer(requester, CommandAnswer::new(line, card)));
        actions
    }

    fn next_rank_text(&mut self, requester: Requester, text: &str) -> Vec<Action> {
        let card = Card::titled(NEXT_RANK.title, text, GREEN);
        self.answer(requester, CommandAnswer::new(text.into(), card))
    }
}
