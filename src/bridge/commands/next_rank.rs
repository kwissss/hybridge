use std::time::Instant;

use super::list::NOT_READ;
use super::{
    CORRECTION_COOLDOWN, Definition, Invocation, Level, OPTIONAL_PLAYER, Run, failure_card,
};
use crate::bridge::answer_style::thousands;
use crate::bridge::auto_ranks::{Climb, Prospects};
use crate::bridge::cards::GREEN;
use crate::bridge::directory::{Player, Unknown, Waiting};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::lookup_answers::AskedPlayer;
use crate::bridge::lookups::{Asking, Profile, Question};
use crate::bridge::member_list::Membership;
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Card, CommandAnswer, Core, Mark, PlayerUuid, Rank, Requester};

pub const NEXT_RANK: Definition = Definition {
    name: "nextrank",
    aliases: &[],
    title: "Next rank",
    description: "Show what a guild member needs for the next rank",
    level: Level::Everyone,
    cooldown: CORRECTION_COOLDOWN,
    arguments: &[OPTIONAL_PLAYER],
    run: Run::Answer(next_rank),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
    switch: None,
};

pub(super) const COMMANDS: &[Definition] = &[NEXT_RANK];

const OFF: &str = "Officers give the ranks in this guild.";

#[derive(Default)]
pub(in crate::bridge) struct NextRanks {
    // A typed name goes through the player directory first.
    pub(in crate::bridge) finding: Waiting<Requester>,
    // The answer names a rank that asks for a SkyBlock level.
    asking: Asking<(Requester, Player)>,
}

struct Condition {
    text: String,
    met: bool,
}

// The number that a member has of the number that a rule asks for.
fn condition(
    least: Option<u32>,
    value: Option<u64>,
    written: impl Fn(String) -> String,
) -> Option<Condition> {
    let least = u64::from(least?);
    let shown = value.map_or_else(|| "unknown".into(), thousands);
    Some(Condition {
        text: written(format!("{shown} of {}", thousands(least))),
        met: value.is_some_and(|value| value >= least),
    })
}

fn conditions(prospects: &Prospects) -> Option<(Rank, Vec<Condition>)> {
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
    let conditions = [level, days, experience].into_iter().flatten().collect();
    Some((rule.rank.clone(), conditions))
}

fn game_list(conditions: &[Condition]) -> String {
    let texts: Vec<&str> = conditions.iter().map(|one| one.text.as_str()).collect();
    match texts.split_last() {
        Some((last, others)) if !others.is_empty() => {
            format!("{} and {last}", others.join(", "))
        }
        _ => texts.concat(),
    }
}

fn next_rank(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    if !core.settings.auto_ranks() {
        return core.next_rank_text(invocation.requester, OFF, now);
    }
    let argument = invocation.argument();
    let requester = invocation.requester;
    let asked = match core.asked_player(&NEXT_RANK, argument, invocation.caller) {
        Ok(asked) => asked,
        Err(text) => return core.next_rank_failure(requester, text, now),
    };
    let (wait, requester) = requester.waits(false);
    let mut actions: Vec<Action> = wait.into_iter().collect();
    actions.extend(match asked {
        AskedPlayer::Known(player) => core.next_rank_of(requester, player, now),
        AskedPlayer::Named(name) => {
            core.next_ranks.finding.push(&name, requester);
            core.find_uuid(&name, now)
        }
    });
    actions
}

impl Core {
    pub(in crate::bridge) fn next_rank_found(
        &mut self,
        requester: Requester,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(player) => self.next_rank_of(requester, player, now),
            Err(unknown) => self.next_rank_failure(requester, unknown.text().plain().into(), now),
        }
    }

    fn next_rank_of(&mut self, requester: Requester, player: Player, now: Instant) -> Vec<Action> {
        let rules = &self.auto_ranks.rules;
        let level_wanted = self.membership(player.uuid) == Membership::In
            && matches!(
                self.climb(rules, player.uuid, now),
                Some(Climb::Rises(prospects)) if prospects.want_level()
            );
        if !level_wanted || !self.settings.lookups() {
            return self.next_rank_answer(requester, &player, now);
        }
        let uuid = player.uuid;
        self.next_ranks.asking.push(uuid, (requester, player));
        self.ask_hypixel(Question::Profile(uuid), now)
    }

    pub(in crate::bridge) fn next_rank_profile(
        &mut self,
        uuid: PlayerUuid,
        profile: &Result<Option<Profile>, String>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, player) in self.next_ranks.asking.collect(uuid) {
            // The player can leave while the lookup runs.
            if self.membership(uuid) == Membership::In {
                actions.extend(self.rank_level_changed(uuid, profile, now));
            }
            actions.extend(self.next_rank_answer(requester, &player, now));
        }
        actions
    }

    fn next_rank_answer(
        &mut self,
        requester: Requester,
        Player { uuid, name }: &Player,
        now: Instant,
    ) -> Vec<Action> {
        if !self.settings.auto_ranks() {
            return self.next_rank_text(requester, OFF, now);
        }
        let plain = name.plain();
        let failure = match self.membership(*uuid) {
            Membership::Unknown => Some(NOT_READ.to_string()),
            Membership::Outside => Some(format!("{plain} isn't in the guild.")),
            Membership::In if self.listed_rank(*uuid).is_none() => Some(format!(
                "{plain}'s guild rank is not known yet. Try again in a minute."
            )),
            Membership::In => None,
        };
        if let Some(text) = failure {
            return self.next_rank_failure(requester, text, now);
        }
        let (line, text) = self.next_rank_forms(*uuid, name, now);
        let text = format!("**{}**\n{text}", NEXT_RANK.title);
        let card = Card::in_depth(GREEN, Some(*uuid), vec![text], Vec::new());
        self.answer(requester, CommandAnswer::new(line, card), now)
    }

    // The line for the game and the text for Discord, which escapes the names.
    fn next_rank_forms(
        &self,
        uuid: PlayerUuid,
        name: &ShownName,
        now: Instant,
    ) -> (String, String) {
        let plain = name.plain();
        let mut prospects = match self.climb(&self.auto_ranks.rules, uuid, now) {
            None | Some(Climb::Unchanged) => {
                let text = |name: &str| format!("Automatic ranks don't change {name}'s rank.");
                return (text(plain), text(&name.to_string()));
            }
            Some(Climb::Held) => {
                let text = |name: &str| {
                    format!("{name} was demoted, so the officers decide on their next rank.")
                };
                return (text(plain), text(&name.to_string()));
            }
            Some(Climb::Rises(prospects)) => prospects,
        };
        // A run refuses guild data that is this old.
        if self.guild_data.state().waiting_for_run(now).is_some() {
            prospects.experience = None;
        }
        let Some((next, conditions)) = conditions(&prospects) else {
            let own = self.listed_rank(uuid).cloned().unwrap_or_default();
            let text = |name: &str, rank: &str| {
                format!("{name} has the rank {rank}, and automatic ranks give no higher one.")
            };
            return (
                text(plain, own.as_str()),
                text(&name.to_string(), &own.to_string()),
            );
        };
        let mut line = format!(
            "{plain}'s next rank is {}, with {}.",
            next.as_str(),
            game_list(&conditions)
        );
        let mut lines = vec![format!("{name}'s next rank is {next}.")];
        lines.extend(conditions.into_iter().map(|condition| {
            if condition.met {
                format!("{} {}", self.mark(Mark::Success), condition.text)
            } else {
                condition.text
            }
        }));
        if let Some((_, rule)) = prospects.best() {
            let gets = |rank: &str| format!("They get {rank} with the next daily run.");
            line.push_str(&format!(" {}", gets(rule.rank.as_str())));
            lines.push(gets(&rule.rank.to_string()));
        }
        (line, lines.join("\n"))
    }

    fn next_rank_failure(
        &mut self,
        requester: Requester,
        text: String,
        now: Instant,
    ) -> Vec<Action> {
        let shown = OutsideText::from(&text).to_string();
        let card = failure_card(NEXT_RANK.title, &shown);
        self.answer(requester, CommandAnswer::new(text, card), now)
    }

    fn next_rank_text(&mut self, requester: Requester, text: &str, now: Instant) -> Vec<Action> {
        let card = Card::titled(NEXT_RANK.title, text, GREEN);
        self.answer(requester, CommandAnswer::new(text.into(), card), now)
    }
}
