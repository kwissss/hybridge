use std::time::{Duration, Instant};

use super::grouped_names::{Group, members_card};
use super::{Argument, Category, Definition, Invocation, Kind, Level, Run};
use crate::bridge::answer_style::plural;
use crate::bridge::bold::bold;
use crate::bridge::chat_line::{ChatLine, ListLine};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_commands::NO_ANSWER;
use crate::bridge::guild_reads::{Answer, GuildList, GuildRead};
use crate::bridge::head_places::in_code;
use crate::bridge::{
    Action, Card, CommandAnswer, Core, Mark, Rank, Requester, commands, line_parser,
};

pub const ONLINE: Definition = Definition {
    category: Some(Category::Guild),
    arguments: &[
        Argument {
            name: "rank",
            description: "Only members with this guild rank",
            max_length: 32,
            required: false,
            kind: Kind::RankFilter,
        },
        Argument {
            name: "count",
            description: "Show only the count",
            max_length: 5,
            required: false,
            kind: Kind::Flag,
        },
    ],
    ..Definition::new(
        "online",
        "Online Members",
        "List the guild members who are online",
        Level::Everyone,
        Duration::from_secs(10),
        Run::Answer(online),
    )
};

// Many members can ask at once, and one /g online answers them all.
fn online(core: &mut Core, invocation: Invocation, _: Instant) -> Vec<Action> {
    let Invocation {
        arguments,
        requester,
        ..
    } = invocation;
    if !core.connections.minecraft() {
        return core.fail_online(requester, NOT_CONNECTED);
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
        matches!(line_parser::parse(text), Some(ChatLine::List(_)))
    }

    fn last_line(&self, text: &str) -> bool {
        matches!(
            line_parser::parse(text),
            Some(ChatLine::List(ListLine::End))
        )
    }

    fn answered(
        self: Box<Self>,
        core: &mut Core,
        answer: Option<Answer>,
        _: Instant,
    ) -> Vec<Action> {
        let requesters = std::mem::take(&mut core.online_asked);
        core.online_answered(requesters, answer)
    }

    fn asked(&self) -> bool {
        true
    }

    fn failed(self: Box<Self>, core: &mut Core, reason: &str, _: Instant) -> Vec<Action> {
        let requesters = std::mem::take(&mut core.online_asked);
        (requesters.into_iter())
            .flat_map(|(requester, _)| core.fail_online(requester, reason))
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

fn nobody(rank: &str) -> String {
    format!("Nobody with the rank {rank} is online.")
}

fn count(list: &GuildList, rank: Option<&str>, groups: &[&(Rank, Vec<String>)]) -> String {
    let online: usize = groups.iter().map(|(_, members)| members.len()).sum();
    match rank {
        Some(rank) => format!("{} with the rank {rank} online.", bold(online)),
        None => format!(
            "{} of {} online.",
            bold(counted(list.online)),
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

fn online_card(
    list: &GuildList,
    options: &OnlineOptions,
    guild: Option<&OutsideText>,
    dot: &str,
) -> Card {
    let groups = groups(list, options);
    let title = match &options.rank {
        Some(typed) => {
            let online: usize = groups.iter().map(|(_, members)| members.len()).sum();
            // The guild can write the rank in other capitals than the member typed.
            let rank = groups.first().map_or(typed, |(rank, _)| rank);
            format!(
                "{} online with the rank {rank}",
                plural(online as u64, "member")
            )
        }
        None => format!("{} online", members(list.online)),
    };
    let shown: Vec<Group> = (groups.into_iter())
        .filter(|_| !options.count)
        .map(|(rank, members)| {
            let names = members.iter().map(|named| {
                let name = named.rsplit(' ').next().unwrap_or(named);
                format!("`{}`", in_code(name))
            });
            Group::counted(&rank.to_string(), names.collect())
        })
        .collect();
    members_card(
        format!("{dot}**{title}**"),
        &shown,
        None,
        guild,
        &members(list.total),
    )
}

// "21 members"
fn members(count: Option<u32>) -> String {
    plural(counted(count).into(), "member")
}

impl Core {
    fn online_answered(&mut self, requesters: Vec<Asked>, answer: Option<Answer>) -> Vec<Action> {
        let whole = answer.as_ref().is_some_and(Answer::whole);
        let list = answer.map(|answer| answer.list()).unwrap_or_default();
        if let Some(name) = &list.name {
            self.shown_guild.name_shown(name.clone());
        }
        let dot = self.mark(Mark::Online);
        let mut actions = Vec::new();
        for (requester, options) in requesters {
            if !whole {
                actions.extend(self.fail_online(requester, NO_ANSWER));
                continue;
            }
            let card = online_card(&list, &options, self.shown_guild.name(), &dot);
            let mut answer = CommandAnswer::new(game_line(&list, &options, true), card);
            if has_list(&list, &options) {
                answer = answer.listed(game_line(&list, &options, false));
            }
            actions.extend(self.answer(requester, answer));
        }
        actions
    }

    pub(in crate::bridge) fn fail_online(
        &mut self,
        requester: Requester,
        text: &str,
    ) -> Vec<Action> {
        let card = commands::failure_card(ONLINE.title, text);
        self.answer(requester, CommandAnswer::new(text.into(), card))
    }
}
