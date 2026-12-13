use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::online::ONLINE;
use super::{Definition, Level, PLAYER, Run};
use crate::bridge::awaiting::{NO_ANSWER, Waiter};
use crate::bridge::chat_line::{self, ChatLine};
use crate::bridge::commands::moderation::{ModerationRequest, audit};
use crate::bridge::commands::{self, result_embed};
use crate::bridge::embeds::{GREEN, RED, YELLOW};
use crate::bridge::{Action, Core, Interaction, Response, commands::replies};

const fn query(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    level: Level,
    line: &'static str,
) -> Definition {
    Definition {
        name,
        title,
        description,
        level,
        cooldown: Duration::from_secs(10),
        arguments: &[],
        run: Run::Query(line),
    }
}

pub const GUILD_INFO: Definition = query(
    "guildinfo",
    "Guild Info",
    "Show the guild's level, experience, and members",
    Level::Everyone,
    "g info",
);

pub const QUEST: Definition = query(
    "quest",
    "Guild Quest",
    "Show the progress of this week's guild quest",
    Level::Everyone,
    "g quest",
);

pub const TOP: Definition = query(
    "top",
    "Top Members",
    "List the members with the most guild experience today",
    Level::Everyone,
    "g top",
);

pub const MEMBER: Definition = Definition {
    arguments: &[PLAYER],
    ..query(
        "member",
        "Guild Member",
        "Show a guild member's rank, join date, and guild experience",
        Level::Everyone,
        "g member",
    )
};

pub const HISTORY: Definition = query(
    "history",
    "Guild History",
    "Show the guild history of the last 24 hours",
    Level::Officer,
    "g history",
);

pub const LOG: Definition = query(
    "log",
    "Guild Log",
    "Show the guild's audit log",
    Level::Officer,
    "g log",
);

pub(super) const COMMANDS: &[Definition] = &[GUILD_INFO, QUEST, TOP, MEMBER, HISTORY, LOG];

// The MOTD page reads the MOTD with this query. It is not in COMMANDS, so no member runs it.
const MOTD_LIST: Definition = query(
    "motd list",
    "MOTD",
    "List the lines of the MOTD",
    Level::Officer,
    "g motd list",
);

// Discord shows at most 4096 characters in an embed's description.
const MAX_OUTPUT: usize = 3900;
// Hypixel's one-line answers when a query has nothing to show.
const NOTHING_TO_SHOW: [&str; 3] = [
    "No one earned guild experience on the ",
    "There is no recent history to display.",
    "You do not have a MOTD!",
];

// A guild command or a page that waits for a query's output.
enum Then {
    // The MOTD page shows the lines.
    ShowMotd,
    // The waitlist reads the free slots.
    FreeSlots,
    // The guild's name goes into the confirmation of /leave.
    Leave(ModerationRequest, Interaction),
}

struct QueryRequest {
    definition: &'static Definition,
    reply_token: String,
    line: String,
    // Hypixel frames the output with dashed lines, which arrive one by one or in one packet.
    open: bool,
    output: Vec<String>,
    then: Option<Then>,
    // The member list for the role sync, which no member asked for.
    roster: bool,
    // The members with an online dot in the member list.
    online: Vec<String>,
}

#[derive(Default)]
pub struct Queries {
    requests: VecDeque<QueryRequest>,
}

// A frame line is dashes, or dashes around a title, as in "-----  Guild: MOTD  -----".
fn frame(line: &str) -> Option<&str> {
    let line = line.trim();
    line.starts_with("----------")
        .then(|| line.trim_matches(|c| c == '-' || c == ' '))
}

impl Core {
    pub(in crate::bridge) fn start_query(
        &mut self,
        definition: &'static Definition,
        argument: Option<String>,
        interaction: Interaction,
    ) -> Vec<Action> {
        let refuse = |text: &str| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::Embed {
                    embed: commands::failure_embed(definition.title, text),
                    ephemeral: true,
                },
            }]
        };
        if !self.connections.minecraft() {
            return refuse("The bridge is not connected to Hypixel.");
        }
        let Run::Query(base) = definition.run else {
            return vec![];
        };
        let line = if definition.arguments.is_empty() {
            base.to_string()
        } else {
            let player = argument.unwrap_or_default();
            // The name goes into a guild command, so a space would add arguments.
            if !commands::valid_player_name(&player) {
                return refuse("That is not a valid player name.");
            }
            format!("{base} {player}")
        };
        self.push_query(QueryRequest {
            definition,
            reply_token: interaction.token.clone(),
            line,
            open: false,
            output: Vec::new(),
            then: None,
            roster: false,
            online: Vec::new(),
        });
        // Officers' queries can show the guild's internals, so only they see them.
        vec![Action::Respond {
            interaction,
            response: Response::Deferred {
                ephemeral: definition.level != Level::Everyone,
            },
        }]
    }

    pub(in crate::bridge) fn query_motd(&mut self) {
        let line = "g motd list".to_string();
        self.push_query(QueryRequest {
            definition: &MOTD_LIST,
            reply_token: String::new(),
            line,
            open: false,
            output: Vec::new(),
            then: Some(Then::ShowMotd),
            roster: false,
            online: Vec::new(),
        });
    }

    pub(in crate::bridge) fn query_roster(&mut self) {
        let line = "g members".to_string();
        self.push_query(QueryRequest {
            definition: &ONLINE,
            reply_token: String::new(),
            line,
            open: false,
            output: Vec::new(),
            then: None,
            roster: true,
            online: Vec::new(),
        });
    }

    // Hypixel's guild info starts with the guild's name, which the /leave confirmation shows.
    pub(in crate::bridge) fn look_up_guild_then_leave(
        &mut self,
        leave: ModerationRequest,
        interaction: Interaction,
    ) {
        let line = "g info".to_string();
        self.push_query(QueryRequest {
            definition: &GUILD_INFO,
            reply_token: String::new(),
            line,
            open: false,
            output: Vec::new(),
            then: Some(Then::Leave(leave, interaction)),
            roster: false,
            online: Vec::new(),
        });
    }

    pub(in crate::bridge) fn query_slots(&mut self) {
        self.push_query(QueryRequest {
            definition: &GUILD_INFO,
            reply_token: String::new(),
            line: "g info".into(),
            open: false,
            output: Vec::new(),
            then: Some(Then::FreeSlots),
            roster: false,
            online: Vec::new(),
        });
    }

    fn push_query(&mut self, request: QueryRequest) {
        self.send_queue.push(request.line.clone());
        self.awaiting.push(Waiter::Query, &request.line);
        self.queries.requests.push_back(request);
    }

    // A line that belongs to the oldest query is used up and goes nowhere else.
    pub(in crate::bridge) fn query_line(
        &mut self,
        line: &str,
        colors: &[(usize, u32)],
        now: Instant,
    ) -> Option<Vec<Action>> {
        if !self.awaiting.order().contains(&Waiter::Query) {
            return None;
        }
        let request = self.queries.requests.front_mut()?;
        // Only the dot's color shows whether a member is online.
        let online = if request.roster {
            chat_line::online_members(line, colors)
        } else {
            Vec::new()
        };
        let parts: Vec<&str> = line.lines().map(str::trim_end).collect();
        if parts.len() > 1
            && let Some(title) = frame(parts[0])
        {
            request.online.extend(online);
            let output = std::iter::once(title)
                .chain(
                    parts[1..]
                        .iter()
                        .copied()
                        .take_while(|part| frame(part).is_none()),
                )
                .map(String::from)
                .collect();
            return Some(self.answered_query(output, now));
        }
        let trimmed = line.trim();
        if let Some(title) = frame(trimmed) {
            if !request.open {
                request.open = true;
                request.output.push(title.to_string());
                return Some(vec![]);
            }
            let output = std::mem::take(&mut request.output);
            return Some(self.answered_query(output, now));
        }
        // Chat and guild notifications between the frames are no output: they take their usual way,
        // so officer chat never shows in a public answer.
        let chat = matches!(
            chat_line::parse(line),
            Some(ChatLine::Message { .. } | ChatLine::GuildNotification { .. })
        );
        if request.open && !chat {
            request.online.extend(online);
            request.output.push(line.trim_end().to_string());
            return Some(vec![]);
        }
        if chat {
            return None;
        }
        let single = NOTHING_TO_SHOW
            .iter()
            .any(|answer| trimmed.starts_with(answer))
            || replies::rejects(trimmed);
        single.then(|| self.answered_query(vec![trimmed.to_string()], now))
    }

    fn answered_query(&mut self, output: Vec<String>, now: Instant) -> Vec<Action> {
        self.awaiting.done(Waiter::Query);
        self.finish_query(output, now)
    }

    fn finish_query(&mut self, output: Vec<String>, now: Instant) -> Vec<Action> {
        let request = self
            .queries
            .requests
            .pop_front()
            .expect("the query is still pending");
        let lines: Vec<&str> = output
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        if request.roster {
            return self.roster_received(&lines, request.online, now);
        }
        if let Some(Then::ShowMotd) = request.then {
            return self.motd_listed(Ok(&lines));
        }
        // Hypixel centers the guild's name at the top of its info.
        if request.definition.name == GUILD_INFO.name
            && let Some(name) = lines.first()
        {
            self.bridge_account.found_guild((*name).to_string());
        }
        if let Some(Then::FreeSlots) = request.then {
            return self.slots_read(&lines, now);
        }
        let text = match lines.as_slice() {
            [] => "Hypixel showed nothing.".to_string(),
            [line] => (*line).to_string(),
            _ => {
                let mut text = lines.join("\n");
                if text.len() > MAX_OUTPUT {
                    let cut = (0..=MAX_OUTPUT)
                        .rev()
                        .find(|&end| text.is_char_boundary(end))
                        .unwrap_or(0);
                    text.truncate(cut);
                    text.push('…');
                }
                format!("```\n{text}\n```")
            }
        };
        if let Some(Then::Leave(mut leave, interaction)) = request.then {
            let Some(guild) = self.bridge_account.guild().map(String::from) else {
                return no_guild_name(&leave, interaction);
            };
            leave.player = guild;
            return self.confirm_leave(leave, interaction, now);
        }
        vec![Action::EditResponse {
            token: request.reply_token,
            embed: result_embed(request.definition.title, &text, GREEN),
        }]
    }

    // The oldest query got no answer in time. Output that came keeps its place.
    pub(in crate::bridge) fn query_expired(&mut self, now: Instant) -> Vec<Action> {
        let Some(request) = self.queries.requests.front_mut() else {
            return vec![];
        };
        if !request.output.is_empty() {
            let output = std::mem::take(&mut request.output);
            return self.finish_query(output, now);
        }
        let request = self.queries.requests.pop_front().expect("checked above");
        if request.roster {
            return self.roster_failed(now);
        }
        match request.then {
            Some(Then::ShowMotd) => self.motd_listed(Err(NO_ANSWER)),
            Some(Then::FreeSlots) => self.slots_read(&[], now),
            Some(Then::Leave(leave, interaction)) => no_guild_name(&leave, interaction),
            None => vec![Action::EditResponse {
                token: request.reply_token,
                embed: result_embed(request.definition.title, NO_ANSWER, YELLOW),
            }],
        }
    }
}

fn no_guild_name(leave: &ModerationRequest, interaction: Interaction) -> Vec<Action> {
    let text = "Hypixel did not show the guild's name. Run /leave again.";
    vec![
        Action::EditResponse {
            token: interaction.token,
            embed: commands::failure_embed(leave.definition.title, text),
        },
        audit(leave, text, RED),
    ]
}
