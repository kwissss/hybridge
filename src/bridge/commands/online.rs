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
use crate::bridge::{Action, Card, Core, MessageRef, Rank, Requester, Response, commands};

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
};

pub(super) const COMMANDS: &[Definition] = &[ONLINE];

// Many members can ask at once, and one /g online answers them all.
fn online(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let Invocation {
        arguments,
        requester,
        origin,
        ..
    } = invocation;
    if !core.connections.minecraft() {
        return core.fail_online(requester, NOT_CONNECTED, false, now);
    }
    let mut actions = Vec::new();
    if let Requester::Slash(interaction, _) = &requester {
        actions.push(Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: false },
        });
    }
    let asked = (requester, OnlineOptions::from_arguments(&arguments), origin);
    match core.read_in_flight::<OnlineRead>() {
        Some(read) => read.requesters.push(asked),
        None => core.read_in_game(OnlineRead {
            requesters: vec![asked],
        }),
    }
    actions
}

// A member who asked for the online list, how, and from which message for a prefix command.
type Asked = (Requester, OnlineOptions, Option<MessageRef>);

// The read of /g online, with each member who asked.
struct OnlineRead {
    requesters: Vec<Asked>,
}

impl GuildRead for OnlineRead {
    fn line(&self) -> String {
        "g online".into()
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
        core.online_answered(self.requesters, answer, now)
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

// Where the list for a prefix command goes.
enum ListTo {
    Reply(MessageRef),
    Channel(NonZeroU64),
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
            self.bridge_account.found_guild(name.clone());
        }
        let mut actions = Vec::new();
        for (requester, options, origin) in requesters {
            if !whole {
                actions.extend(self.fail_online(requester, NO_ANSWER, true, now));
                continue;
            }
            actions.extend(match requester {
                Requester::Game(chat) => {
                    // The list answers a prefix command from a bridge channel there, and goes to
                    // the guild channel for one from the game.
                    let sent = match origin {
                        Some(origin) => Some(ListTo::Reply(origin)),
                        None => self.access().guild_channel().map(ListTo::Channel),
                    }
                    .filter(|_| has_list(&list, &options));
                    let line = game_line(&list, &options, sent.is_some());
                    let mut actions = self.reply_in_game(chat, line, now);
                    if let Some(sent) = sent {
                        let card = online_card(&list, &options, |name| {
                            self.link_of_player(name).map(|link| link.discord)
                        });
                        actions.push(match sent {
                            ListTo::Reply(origin) => origin.reply(card),
                            ListTo::Channel(channel) => Action::PostCard { channel, card },
                        });
                    }
                    actions
                }
                Requester::Slash(interaction, chat) => {
                    if let Some(chat) = chat {
                        let line = game_line(&list, &options, true);
                        self.answer_in_game(Some(chat), line);
                    }
                    let card = online_card(&list, &options, |name| {
                        self.link_of_player(name).map(|link| link.discord)
                    });
                    vec![Action::EditResponse { interaction, card }]
                }
            });
        }
        actions
    }

    // A deferred slash command already has its first response, so the answer edits it.
    pub(in crate::bridge) fn fail_online(
        &mut self,
        requester: Requester,
        text: &str,
        deferred: bool,
        now: Instant,
    ) -> Vec<Action> {
        let card = commands::failure_card(ONLINE.title, text);
        if let Requester::Slash(_, chat) = &requester {
            self.answer_in_game(*chat, text.into());
        }
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text.into(), now),
            Requester::Slash(interaction, _) if deferred => {
                vec![Action::EditResponse { interaction, card }]
            }
            Requester::Slash(interaction, _) => vec![Action::Respond {
                interaction,
                response: Response::Card(card),
            }],
        }
    }
}
