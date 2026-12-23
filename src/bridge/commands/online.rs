use std::fmt;
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::{Argument, Definition, Invocation, Kind, Level, Run};
use crate::bridge::cards::GREEN;
use crate::bridge::chat_line::{self, ChatLine, ListLine};
use crate::bridge::components::grouped;
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::guild_reads::{Answer, GuildList, GuildRead};
use crate::bridge::runner::NO_ANSWER;
use crate::bridge::{Action, Card, CommandAnswer, Core, Rank, Requester, commands};

pub const ONLINE: Definition = Definition {
    name: "online",
    aliases: &[],
    title: "Online Members",
    description: "List the guild members who are online",
    level: Level::Everyone,
    cooldown: Duration::from_secs(10),
    arguments: &[
        Argument {
            name: "rank",
            description: "Only members with this guild rank",
            max_length: 32,
            required: false,
            kind: Kind::Text,
        },
        Argument {
            name: "count",
            description: "Show only the count",
            max_length: 5,
            required: false,
            kind: Kind::Flag,
        },
    ],
    run: Run::Answer(online),
    limit: None,
    approval: None,
    link_hint: false,
    always_in_game: false,
    grantable: false,
};

pub(super) const COMMANDS: &[Definition] = &[ONLINE];

// Many members can ask at once, and one /g online answers them all.
fn online(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let Invocation {
        arguments,
        requester,
        ..
    } = invocation;
    if !core.connections.minecraft() {
        return core.fail_online(requester, NOT_CONNECTED, now);
    }
    let (wait, requester) = requester.waits(false);
    if core.online_asked.is_empty() {
        core.read_in_game(OnlineRead);
    }
    let asked = (requester, OnlineOptions::from_arguments(&arguments));
    core.online_asked.push(asked);
    wait.into_iter().collect()
}

// A member who asked for the online list, and how.
pub(in crate::bridge) type Asked = (Requester, OnlineOptions);

// The read of /g online, which answers each member in `online_asked`.
struct OnlineRead;

impl GuildRead for OnlineRead {
    fn kind(&self) -> &'static str {
        "g online"
    }

    // A refusal is no list, so it takes its usual way as a chat line.
    fn one_line(&self, _: &str) -> bool {
        false
    }

    // A list line shows what it is, so the list needs no opening boundary.
    fn opens(&self, text: &str) -> bool {
        matches!(chat_line::parse(text), Some(ChatLine::List(_)))
    }

    fn last_line(&self, text: &str) -> bool {
        matches!(chat_line::parse(text), Some(ChatLine::List(ListLine::End)))
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action> {
        let requesters = std::mem::take(&mut core.online_asked);
        core.online_answered(requesters, answer, now)
    }

    fn asked(&self) -> bool {
        true
    }

    fn failed(self: Box<Self>, core: &mut Core, reason: &str, now: Instant) -> Vec<Action> {
        let requesters = std::mem::take(&mut core.online_asked);
        (requesters.into_iter())
            .flat_map(|(requester, _)| core.fail_online(requester, reason, now))
            .collect()
    }
}

// Members in the game can run /g online themselves, so the game never gets the names.
fn game_line(list: &GuildList, options: &OnlineOptions, listed_on_discord: bool) -> String {
    let groups = groups(list, options);
    if let Some(rank) = &options.rank
        && groups.is_empty()
    {
        return nobody(rank.as_str());
    }
    let line = count(list, options.rank.as_ref().map(Rank::as_str), &groups);
    if listed_on_discord && !options.count {
        format!("{line} List sent to Discord.")
    } else {
        line
    }
}

// The count option and a rank that nobody online has leave no list to send.
fn has_list(list: &GuildList, options: &OnlineOptions) -> bool {
    !options.count && (options.rank.is_none() || !groups(list, options).is_empty())
}

fn groups<'a>(list: &'a GuildList, options: &OnlineOptions) -> Vec<&'a (Rank, Vec<String>)> {
    list.groups
        .iter()
        .filter(|(rank, _)| options.rank.as_ref().is_none_or(|wanted| rank == wanted))
        .collect()
}

fn nobody(rank: impl fmt::Display) -> String {
    format!("Nobody with the rank {rank} is online.")
}

fn count(
    list: &GuildList,
    rank: Option<impl fmt::Display>,
    groups: &[&(Rank, Vec<String>)],
) -> String {
    let online: usize = groups.iter().map(|(_, members)| members.len()).sum();
    match rank {
        Some(rank) => format!("{online} with the rank {rank} online."),
        None => format!(
            "{} of {} online.",
            counted(list.online),
            counted(list.total)
        ),
    }
}

// A count that the list left out shows as 0.
fn counted(count: Option<u32>) -> u32 {
    count.unwrap_or_default()
}

pub struct OnlineOptions {
    pub rank: Option<Rank>,
    pub count: bool,
}

impl OnlineOptions {
    pub fn from_arguments(arguments: &[String]) -> Self {
        Self {
            rank: arguments
                .first()
                .filter(|rank| !rank.is_empty())
                .map(|rank| Rank::from(rank.as_str())),
            count: arguments.get(1).is_some_and(|count| count == "true"),
        }
    }
}

// A list too long for one card ends with the number of members that it leaves out, as /list
// does. A linked member shows with their Discord mention, which a card shows without a ping.
pub fn online_card(
    list: &GuildList,
    options: &OnlineOptions,
    discord_of: impl Fn(&str) -> Option<NonZeroU64>,
) -> Card {
    let title = format!(
        "Online Members: {} of {}",
        counted(list.online),
        counted(list.total)
    );
    let groups = groups(list, options);
    if let Some(rank) = &options.rank
        && groups.is_empty()
    {
        return Card::titled(&title, &nobody(rank), GREEN);
    }
    if options.count {
        return Card::titled(&title, &count(list, options.rank.as_ref(), &groups), GREEN);
    }
    let shown: Vec<(String, Vec<String>)> = groups
        .into_iter()
        .map(|(rank, members)| {
            let members = members.iter().map(|member| {
                let name = member.rsplit(' ').next().unwrap_or(member);
                match discord_of(name) {
                    Some(discord) => format!("`{member}` <@{discord}>"),
                    None => format!("`{member}`"),
                }
            });
            (format!("**{rank}**"), members.collect())
        })
        .collect();
    let text = grouped(&shown, format!("**{title}**\n").len());
    Card::titled(&title, &text, GREEN)
}

impl Core {
    fn online_answered(
        &mut self,
        requesters: Vec<Asked>,
        answer: Option<Answer>,
        now: Instant,
    ) -> Vec<Action> {
        let whole = answer.as_ref().is_some_and(Answer::whole);
        let list = answer.map(|answer| answer.list()).unwrap_or_default();
        if let Some(name) = &list.name {
            self.shown_guild.name_shown(name.clone());
        }
        let mut actions = Vec::new();
        for (requester, mut options) in requesters {
            if !whole {
                actions.extend(self.fail_online(requester, NO_ANSWER, now));
                continue;
            }
            // Players put any characters after a command that they send again, so a word that is no
            // rank of the guild counts as none. A slash command has a field for the rank.
            options.rank = (options.rank).filter(|rank| {
                requester.is_slash()
                    || !self.guild_ranks().lacks(rank)
                    || list.groups.iter().any(|(listed, _)| listed == rank)
            });
            let card = online_card(&list, &options, |name| {
                self.link_of_player(name).map(|link| link.discord)
            });
            let mut answer = CommandAnswer::new(game_line(&list, &options, true), card);
            if has_list(&list, &options) {
                answer = answer.listed(game_line(&list, &options, false));
            }
            actions.extend(self.answer(requester, answer, now));
        }
        actions
    }

    pub(in crate::bridge) fn fail_online(
        &mut self,
        requester: Requester,
        text: &str,
        now: Instant,
    ) -> Vec<Action> {
        let card = commands::failure_card(ONLINE.title, text);
        self.answer(requester, CommandAnswer::new(text.into(), card), now)
    }
}
