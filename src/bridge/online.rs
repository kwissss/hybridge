use std::num::NonZeroU64;

use super::embeds::{Embed, GREEN};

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
