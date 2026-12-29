use std::time::Instant;

use super::list::NOT_READ;
use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::answer_style::{decimals, duration, thousands};
use crate::bridge::auto_rank_checks::ReadValues;
use crate::bridge::auto_ranks::{Climb, Prospects};
use crate::bridge::bold::{bold, without_bold};
use crate::bridge::cards::{GREEN, hypixel_read, unix};
use crate::bridge::coleweight::{OwnWeight, Reading, meets_place, top};
use crate::bridge::directory::Player;
use crate::bridge::hypixel_answers::Asked;
use crate::bridge::in_game::GameLine;
use crate::bridge::lookups::{Profile, Question, Read};
use crate::bridge::member_list::Membership;
use crate::bridge::rank_rule::has_conditions;
use crate::bridge::requester::Caller;
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Card, Chat, CommandAnswer, Core, Mark, PlayerUuid, Rank, Requester};

pub const NEXT_RANK: Definition = Definition {
    name: "nextrank",
    aliases: &[],
    title: "Next rank",
    description: "Show what a guild member needs for the next rank, and promote them when they have it",
    category: Some(Category::Guild),
    game_help: None,
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Answer(next_rank),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    prefix_names: &[],
    second_words: &[],
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[NEXT_RANK];

const OFF: &str = "Officers give the ranks in this guild.";

// A player without a SkyBlock profile has level 0.
fn level_of(read: &Result<Read<Option<Profile>>, String>) -> Option<u64> {
    let read = read.as_ref().ok()?;
    Some(read.found.as_ref().map_or(0, |profile| profile.best_level))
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

struct Condition {
    // The member's own value is bold in the line, and the card shows the text without bold.
    text: String,
    // For a line of the game that is too long with the whole text.
    short: Option<String>,
    met: bool,
}

// The number that a member has of the number that a rule asks for.
fn condition(
    least: Option<u32>,
    value: Option<u64>,
    written: impl Fn(String) -> String,
) -> Option<Condition> {
    let least = u64::from(least?);
    let shown = value.map_or_else(|| "unknown".into(), |value| bold(thousands(value)));
    Some(Condition {
        text: written(format!("{shown} of {}", thousands(least))),
        short: None,
        met: value.is_some_and(|value| value >= least),
    })
}

fn conditions(prospects: &Prospects, detail: Option<String>) -> Option<(Rank, Vec<Condition>)> {
    let rule = prospects.next()?;
    let level = condition(rule.level, prospects.level, |count| {
        format!("SkyBlock level {count}")
    });
    let days = condition(rule.days, prospects.days, |count| {
        format!("{count} days in the guild")
    });
    let experience = condition(rule.experience, prospects.experience, |count| {
        format!("{count} guild experience in 7 days")
    });
    let place = rule.global_place.map(|lowest| {
        let shown = (prospects.place)
            .map_or_else(|| "unknown".into(), |place| bold(thousands(place.into())));
        let place = format!("coleweight place {shown} (needs {}", top(lowest));
        Condition {
            text: match detail {
                Some(detail) => format!("{place}{detail})"),
                None => format!("{place})"),
            },
            short: Some(format!("{place})")),
            met: meets_place(prospects.place, lowest),
        }
    });
    let conditions = [level, days, experience, place];
    Some((
        rule.rank.clone(),
        conditions.into_iter().flatten().collect(),
    ))
}

fn game_list(conditions: &[Condition], short: bool) -> String {
    let texts: Vec<&str> = (conditions.iter())
        .map(|one| one.short.as_deref().filter(|_| short).unwrap_or(&one.text))
        .collect();
    match texts.split_last() {
        Some((last, others)) if !others.is_empty() => {
            format!("{} and {last}", others.join(", "))
        }
        _ => texts.concat(),
    }
}

fn next_rank(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if !core.settings.auto_ranks() {
        return core.next_rank_text(invocation.requester, OFF);
    }
    let argument = invocation.argument();
    let requester = invocation.requester;
    let by = invocation.caller.clone();
    let asked = match core.asked_player(&NEXT_RANK, argument, invocation.caller) {
        Ok(asked) => asked,
        Err(text) => return core.lookup_failure(&NEXT_RANK, requester, text),
    };
    core.run_player_command(
        &NEXT_RANK,
        requester,
        asked,
        PlayerCommand::NextRank(by),
        now,
    )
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
            self.next_ranks.unplaced.push((requester, player, by));
            return self.ask_guild_data(Asked::BySomebody, now);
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
                prospects.want_level() && self.settings.lookups(),
                (prospects.want_experience() || prospects.want_join_date())
                    && self.may_ask_guild_data(now),
                prospects.want_place() && self.settings.coleweight(),
            ),
            _ => (false, false, false),
        };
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
            actions.extend(self.ask_hypixel(Question::Profile(uuid), now));
        }
        if guild {
            actions.extend(self.ask_guild_data(Asked::BySomebody, now));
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
        read: &Result<Read<Option<Profile>>, String>,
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

    // The line for the game and the text for Discord, which escapes the names.
    fn next_rank_forms(
        &self,
        uuid: PlayerUuid,
        name: &ShownName,
        read: &ReadValues,
        given: Option<Rank>,
        place_detail: Option<String>,
        now: Instant,
    ) -> (String, String) {
        let both = |text: &dyn Fn(&str) -> String| (text(name.plain()), text(&name.to_string()));
        let loss = self.rank_loss_forms(uuid, now);
        let with_loss = |(line, card): (String, String)| match &loss {
            Some((game, discord)) => (format!("{line} {game}"), format!("{card}\n{discord}")),
            None => (line, card),
        };
        let prospects = match self.checked_climb(uuid, read, now) {
            None | Some(Climb::Unchanged) => {
                return both(&|name| format!("Automatic ranks don't change {name}'s rank."));
            }
            Some(Climb::Held) => {
                return with_loss(both(&|name| {
                    format!("{name} was demoted, so the officers decide on their next rank.")
                }));
            }
            Some(Climb::Rises(prospects)) => prospects,
        };
        // An unknown rank can lie below the next one that the bridge knows.
        if (given.is_none() || prospects.next().is_none())
            && let Some(rule) =
                (self.unplaced(&self.auto_ranks.rules)).find(|rule| has_conditions(rule))
        {
            return with_loss(self.unknown_next_rank(name, &rule.rank));
        }
        let Some((next, conditions)) = conditions(&prospects, place_detail) else {
            let own = self.listed_rank(uuid).cloned().unwrap_or_default();
            let text = |name: &str, rank: &str| {
                format!("{name} has the rank {rank}, and automatic ranks give no higher one.")
            };
            return with_loss((
                text(&bold(name.plain()), &bold(own.as_str())),
                text(&name.to_string(), &own.to_string()),
            ));
        };
        let gets = |rank: &str| format!("They get {rank} now.");
        let game_line = |short| {
            let mut line = format!(
                "{}'s next rank is {}, with {}.",
                bold(name.plain()),
                bold(next.as_str()),
                game_list(&conditions, short)
            );
            if let Some(rank) = &given {
                line.push_str(&format!(" {}", gets(rank.as_str())));
            } else if let Some((loss, _)) = &loss {
                line.push_str(&format!(" {loss}"));
            }
            line
        };
        let mut line = game_line(false);
        let room = GameLine::room(Chat::Guild.chat_prefix());
        if GameLine::chat_text_length(&without_bold(&line), self.settings.filtered_words()) > room {
            line = game_line(true);
        }
        let mut lines = vec![format!("{name}'s next rank is {next}.")];
        lines.extend(conditions.iter().map(|condition| {
            let text = without_bold(&condition.text);
            if condition.met {
                format!("{} {text}", self.mark(Mark::Success))
            } else {
                text
            }
        }));
        lines.extend(match given {
            Some(rank) => Some(gets(&rank.to_string())),
            None => loss.map(|(_, loss)| loss),
        });
        (line, lines.join("\n"))
    }

    // For a member above whom a rank can be that the member list does not name.
    fn unknown_next_rank(&self, name: &ShownName, unplaced: &Rank) -> (String, String) {
        let text = |name: &str, rank: &str| {
            if self.settings.lookups() {
                format!(
                    "Hybridge couldn't read the guild's ranks, so {name}'s next rank isn't known. \
                     Try again in 5 minutes."
                )
            } else {
                format!(
                    "Nobody holds {rank}, so Hybridge can't tell if it's {name}'s next rank. Ask \
                     an officer."
                )
            }
        };
        (
            text(name.plain(), unplaced.as_str()),
            text(&name.to_string(), &unplaced.to_string()),
        )
    }

    // What a running grace period takes from the member, for the game and for Discord.
    fn rank_loss_forms(&self, uuid: PlayerUuid, now: Instant) -> Option<(String, String)> {
        let grace = self.rank_records.grace(uuid)?;
        let (rank, place) = (&grace.rank, top(grace.place));
        let left = grace.until.duration_since(self.wall_time(now)).ok();
        let (game, discord) = match left.filter(|left| !left.is_zero()) {
            Some(left) => (
                format!("in {}", duration(left)),
                format!("<t:{}:R>", unix(grace.until)),
            ),
            None => {
                let when = match self.demotion_waits(grace) {
                    true => "once Hybridge knows the guild's ranks",
                    false => "with the next daily run",
                };
                (when.into(), when.into())
            }
        };
        let text = |rank: &str, when: &str| {
            format!("Without a coleweight place in {place}, they lose {rank} {when}.")
        };
        Some((
            text(rank.as_str(), &game),
            text(&rank.to_string(), &discord),
        ))
    }

    fn next_rank_text(&mut self, requester: Requester, text: &str) -> Vec<Action> {
        let card = Card::titled(NEXT_RANK.title, text, GREEN);
        self.answer(requester, CommandAnswer::new(text.into(), card))
    }
}
