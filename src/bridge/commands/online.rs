use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::{Argument, Definition, Invocation, Kind, Level, Run};
use crate::bridge::awaiting::{NO_ANSWER, Waiter};
use crate::bridge::chat_line::{self, ChatLine, ListLine};
use crate::bridge::embeds::{Embed, GREEN};
use crate::bridge::{
    Action, Core, ONLINE_QUERY, OnlineRequest, Requester, Response, commands, in_game,
};

pub const ONLINE: Definition = Definition {
    name: "online",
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
            description: "Only the number of online members",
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
        ..
    } = invocation;
    if !core.connections.minecraft() {
        return core.fail_online(
            requester,
            "The bridge is not connected to Hypixel.",
            false,
            now,
        );
    }
    let mut actions = Vec::new();
    if let Requester::Slash(interaction, _) = &requester {
        actions.push(Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: false },
        });
    }
    let request = core.online_request.get_or_insert_with(|| {
        core.send_queue.push(ONLINE_QUERY);
        core.awaiting.push(Waiter::Online, ONLINE_QUERY);
        OnlineRequest {
            requesters: Vec::new(),
            list: OnlineList::default(),
        }
    });
    request
        .requesters
        .push((requester, OnlineOptions::from_arguments(&arguments)));
    actions
}

#[derive(Debug, Default)]
pub struct OnlineList {
    pub groups: Vec<(String, Vec<String>)>,
    pub online: u32,
    pub total: u32,
}

// Names that do not fit in `room` bytes become a count, so the reply stays one line.
pub fn online_line(list: &OnlineList, options: &OnlineOptions, room: usize) -> String {
    let groups = groups(list, options);
    if let Some(rank) = &options.rank
        && groups.is_empty()
    {
        return nobody(rank);
    }
    if options.count {
        return count(list, options, &groups);
    }
    let names: Vec<&str> = groups
        .iter()
        .flat_map(|(_, members)| members)
        .map(|member| member.rsplit(' ').next().unwrap_or(member))
        .collect();
    let mut line = match &options.rank {
        Some(rank) => format!("{rank} online:"),
        None => format!("Online {}/{}:", list.online, list.total),
    };
    for (shown, name) in names.iter().enumerate() {
        let separator = if shown == 0 { " " } else { ", " };
        let rest = names.len() - shown - 1;
        let more = if rest == 0 {
            0
        } else {
            format!(" and {rest} more").len()
        };
        if line.len() + separator.len() + name.len() + more > room {
            line.push_str(&format!(" and {} more", names.len() - shown));
            return line;
        }
        line.push_str(separator);
        line.push_str(name);
    }
    line
}

fn groups<'a>(list: &'a OnlineList, options: &OnlineOptions) -> Vec<&'a (String, Vec<String>)> {
    list.groups
        .iter()
        .filter(|(rank, _)| {
            options
                .rank
                .as_ref()
                .is_none_or(|wanted| rank.eq_ignore_ascii_case(wanted))
        })
        .collect()
}

fn nobody(rank: &str) -> String {
    format!("Nobody with the rank {rank} is online.")
}

fn count(list: &OnlineList, options: &OnlineOptions, groups: &[&(String, Vec<String>)]) -> String {
    let online: usize = groups.iter().map(|(_, members)| members.len()).sum();
    match &options.rank {
        Some(rank) => format!("{online} with the rank {rank} online."),
        None => format!("{} of {} online.", list.online, list.total),
    }
}

pub struct OnlineOptions {
    pub rank: Option<String>,
    pub count: bool,
}

impl OnlineOptions {
    pub fn from_arguments(arguments: &[String]) -> Self {
        Self {
            rank: arguments.first().filter(|rank| !rank.is_empty()).cloned(),
            count: arguments.get(1).is_some_and(|count| count == "true"),
        }
    }
}

// Discord shows at most 4096 characters in an embed's description.
const MAX_DESCRIPTION: usize = 4000;

// A list too long for one embed goes over several, so a big guild never fails.
// A linked member shows with their Discord mention, which an embed shows without a ping.
pub fn online_embeds(
    list: &OnlineList,
    options: &OnlineOptions,
    discord_of: impl Fn(&str) -> Option<NonZeroU64>,
) -> Vec<Embed> {
    let embed = |author: Option<String>, description: String| Embed {
        author,
        icon_url: None,
        color: GREEN,
        description,
        fields: Vec::new(),
    };
    let title = format!("Online Members: {} of {}", list.online, list.total);
    let groups = groups(list, options);
    if let Some(rank) = &options.rank
        && groups.is_empty()
    {
        return vec![embed(Some(title), nobody(rank))];
    }
    if options.count {
        return vec![embed(Some(title), count(list, options, &groups))];
    }
    // A rank too long for one embed goes on over several lines.
    let mut lines = Vec::new();
    for (rank, members) in groups {
        let mut line = format!("**{rank}**:");
        let mut first = true;
        for member in members {
            let name = member.rsplit(' ').next().unwrap_or(member);
            let shown = match discord_of(name) {
                Some(discord) => format!("`{member}` <@{discord}>"),
                None => format!("`{member}`"),
            };
            if !first && line.len() + 2 + shown.len() > MAX_DESCRIPTION {
                lines.push(std::mem::replace(
                    &mut line,
                    format!("**{rank}** (continued):"),
                ));
                first = true;
            }
            line.push_str(if first { " " } else { ", " });
            line.push_str(&shown);
            first = false;
        }
        lines.push(line);
    }
    let mut descriptions = vec![String::new()];
    for line in lines {
        let current = descriptions.last_mut().expect("starts with one");
        if !current.is_empty() && current.len() + 1 + line.len() > MAX_DESCRIPTION {
            descriptions.push(String::new());
        }
        let current = descriptions.last_mut().expect("starts with one");
        if !current.is_empty() {
            current.push('\n');
        }
        current.push_str(&line);
    }
    descriptions
        .into_iter()
        .enumerate()
        .map(|(i, description)| embed((i == 0).then(|| title.clone()), description))
        .collect()
}

// The lines of Hypixel's /g online output, frames included.
pub(in crate::bridge) fn is_output(line: &str) -> bool {
    line.trim().starts_with("----------")
        || matches!(chat_line::parse(line), Some(ChatLine::List(_)))
}

impl Core {
    // The online list did not come in time.
    pub(in crate::bridge) fn online_expired(&mut self, now: Instant) -> Vec<Action> {
        let Some(request) = self.online_request.take() else {
            return vec![];
        };
        let mut actions = Vec::new();
        for (requester, _) in request.requesters {
            actions.extend(self.fail_online(requester, NO_ANSWER, true, now));
        }
        actions
    }

    pub(in crate::bridge) fn collect_online(
        &mut self,
        list_line: ListLine,
        now: Instant,
    ) -> Vec<Action> {
        if let ListLine::Name(name) = list_line {
            self.bridge_account.found_guild(name);
            return vec![];
        }
        let Some(request) = &mut self.online_request else {
            return vec![];
        };
        let list = &mut request.list;
        match list_line {
            // Kept above, whether or not a list was asked for.
            ListLine::Name(_) => {}
            ListLine::Rank(rank) => list.groups.push((rank, Vec::new())),
            ListLine::Members(members) => {
                if let Some((_, group)) = list.groups.last_mut() {
                    group.extend(members);
                }
            }
            ListLine::Total(total) => list.total = total,
            ListLine::Online(online) => list.online = online,
            ListLine::End => {
                let request = self
                    .online_request
                    .take()
                    .expect("the request is still pending");
                self.awaiting.done(Waiter::Online);
                let mut actions = Vec::new();
                for (requester, options) in request.requesters {
                    actions.extend(match requester {
                        Requester::Game(chat) => {
                            let line =
                                online_line(&request.list, &options, in_game::line_room(chat));
                            self.reply_in_game(chat, line, now)
                        }
                        Requester::Slash(interaction, chat) => {
                            if let Some(chat) = chat {
                                let line =
                                    online_line(&request.list, &options, in_game::line_room(chat));
                                self.answer_in_game(Some(chat), line);
                            }
                            let links = &self.links;
                            let mut embeds = online_embeds(&request.list, &options, |name| {
                                links.of_player(name).map(|link| link.discord)
                            })
                            .into_iter();
                            let first = embeds.next().expect("one embed at least");
                            std::iter::once(Action::EditResponse {
                                token: interaction.token.clone(),
                                embed: first,
                            })
                            .chain(embeds.map(|embed| Action::FollowUp {
                                token: interaction.token.clone(),
                                embed,
                            }))
                            .collect()
                        }
                    });
                }
                return actions;
            }
        }
        vec![]
    }

    // A deferred slash command already has its first response, so the answer edits it.
    pub(in crate::bridge) fn fail_online(
        &mut self,
        requester: Requester,
        text: &str,
        deferred: bool,
        now: Instant,
    ) -> Vec<Action> {
        let embed = commands::failure_embed(ONLINE.title, text);
        if let Requester::Slash(_, chat) = &requester {
            self.answer_in_game(*chat, text.into());
        }
        match requester {
            Requester::Game(chat) => self.reply_in_game(chat, text.into(), now),
            Requester::Slash(interaction, _) if deferred => vec![Action::EditResponse {
                token: interaction.token,
                embed,
            }],
            Requester::Slash(interaction, _) => vec![Action::Respond {
                interaction,
                response: Response::Embed {
                    embed,
                    ephemeral: false,
                },
            }],
        }
    }
}
