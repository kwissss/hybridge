use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::chat_line::{self, ChatLine};
use super::commands::{self, Command, Definition, Level, result_embed};
use super::embeds::{GREEN, RED, YELLOW};
use super::moderation::{ModerationRequest, audit};
use super::{Action, Core, Interaction, Outgoing, Response, replies};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
// Discord shows at most 4096 characters in an embed's description.
const MAX_OUTPUT: usize = 3900;
// Hypixel's one-line answers when a query has nothing to show.
const NOTHING_TO_SHOW: [&str; 2] = [
    "No one earned guild experience on the ",
    "There is no recent history to display.",
];

// A guild command that waits for a query's output.
enum Then {
    // The MOTD goes into the audit entry of the clear.
    ClearMotd(ModerationRequest),
    // The guild's name goes into the confirmation of /leave.
    Leave(ModerationRequest, Interaction),
}

struct QueryRequest {
    definition: &'static Definition,
    reply_token: String,
    line: String,
    // Set once the line goes out, so time in the send queue does not count.
    deadline: Option<Instant>,
    // Hypixel frames the output with dashed lines, which arrive one by one or in one packet.
    open: bool,
    output: Vec<String>,
    then: Option<Then>,
    // The member list for the role sync, which no member asked for.
    roster: bool,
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
    pub(super) fn start_query(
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
        if !self.minecraft_up {
            return refuse("The bridge is not connected to Hypixel.");
        }
        let line = match definition.command {
            Command::GuildInfo => "g info".to_string(),
            Command::Quest => "g quest".into(),
            Command::Top => "g top".into(),
            Command::Member => {
                let player = argument.unwrap_or_default();
                // The name goes into a guild command, so a space would add arguments.
                if !commands::valid_player_name(&player) {
                    return refuse("That is not a valid player name.");
                }
                format!("g member {player}")
            }
            Command::History => "g history".into(),
            Command::Log => "g log".into(),
            Command::MotdPreview => "g motd preview".into(),
            Command::MotdList => "g motd list".into(),
            _ => return vec![],
        };
        self.send_queue.push_back(Outgoing {
            text: line.clone(),
            origin: None,
            last_part: true,
        });
        self.queries.requests.push_back(QueryRequest {
            definition,
            reply_token: interaction.token.clone(),
            line,
            deadline: None,
            open: false,
            output: Vec::new(),
            then: None,
            roster: false,
        });
        // Officers' queries can show the guild's internals, so only they see them.
        vec![Action::Respond {
            interaction,
            response: Response::Deferred {
                ephemeral: definition.level != Level::Everyone,
            },
        }]
    }

    pub(super) fn read_motd_then_clear(&mut self, clear: ModerationRequest) {
        let line = "g motd list".to_string();
        self.send_queue.push_back(Outgoing {
            text: line.clone(),
            origin: None,
            last_part: true,
        });
        self.queries.requests.push_back(QueryRequest {
            definition: &commands::MOTD_LIST,
            reply_token: String::new(),
            line,
            deadline: None,
            open: false,
            output: Vec::new(),
            then: Some(Then::ClearMotd(clear)),
            roster: false,
        });
    }

    pub(super) fn query_roster(&mut self) {
        let line = "g members".to_string();
        self.send_queue.push_back(Outgoing {
            text: line.clone(),
            origin: None,
            last_part: true,
        });
        self.queries.requests.push_back(QueryRequest {
            definition: &commands::ONLINE,
            reply_token: String::new(),
            line,
            deadline: None,
            open: false,
            output: Vec::new(),
            then: None,
            roster: true,
        });
    }

    // Hypixel's guild info starts with the guild's name, which the /leave confirmation shows.
    pub(super) fn look_up_guild_then_leave(
        &mut self,
        leave: ModerationRequest,
        interaction: Interaction,
    ) {
        let line = "g info".to_string();
        self.send_queue.push_back(Outgoing {
            text: line.clone(),
            origin: None,
            last_part: true,
        });
        self.queries.requests.push_back(QueryRequest {
            definition: &commands::GUILD_INFO,
            reply_token: String::new(),
            line,
            deadline: None,
            open: false,
            output: Vec::new(),
            then: Some(Then::Leave(leave, interaction)),
            roster: false,
        });
    }

    pub(super) fn query_sent(&mut self, line: &str, now: Instant) {
        if let Some(request) = self
            .queries
            .requests
            .iter_mut()
            .find(|request| request.deadline.is_none() && request.line == line)
        {
            request.deadline = Some(now + REPLY_TIMEOUT);
        }
    }

    // A line that belongs to the oldest query is used up and goes nowhere else.
    pub(super) fn query_line(&mut self, line: &str, now: Instant) -> Option<Vec<Action>> {
        let request = self.queries.requests.front_mut()?;
        request.deadline?;
        let parts: Vec<&str> = line.lines().map(str::trim_end).collect();
        if parts.len() > 1
            && let Some(title) = frame(parts[0])
        {
            let output = std::iter::once(title)
                .chain(
                    parts[1..]
                        .iter()
                        .copied()
                        .take_while(|part| frame(part).is_none()),
                )
                .map(String::from)
                .collect();
            return Some(self.finish_query(output, now));
        }
        let trimmed = line.trim();
        if let Some(title) = frame(trimmed) {
            if !request.open {
                request.open = true;
                request.output.push(title.to_string());
                return Some(vec![]);
            }
            let output = std::mem::take(&mut request.output);
            return Some(self.finish_query(output, now));
        }
        // Chat and guild activity between the frames are no output: they take their usual way,
        // so officer chat never shows in a public answer.
        let chat = matches!(
            chat_line::parse(line),
            Some(ChatLine::Message { .. } | ChatLine::GuildActivity { .. })
        );
        if request.open && !chat {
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
        single.then(|| self.finish_query(vec![trimmed.to_string()], now))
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
            return self.roster_received(&lines, now);
        }
        // Hypixel centers the guild's name at the top of its info.
        if request.definition.command == Command::GuildInfo
            && let Some(name) = lines.first()
        {
            self.guild_name = Some((*name).to_string());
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
        match request.then {
            Some(Then::ClearMotd(mut clear)) => {
                clear.before = Some(text);
                self.queue_moderation(clear);
                return vec![];
            }
            Some(Then::Leave(mut leave, interaction)) => {
                let Some(guild) = self.guild_name.clone() else {
                    return no_guild_name(&leave, interaction);
                };
                leave.player = guild;
                return self.confirm_leave(leave, interaction, now);
            }
            None => {}
        }
        vec![Action::EditResponse {
            token: request.reply_token,
            embed: result_embed(request.definition.title, &text, GREEN),
        }]
    }

    pub(super) fn query_timeouts(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        while let Some(request) = self.queries.requests.front_mut() {
            if request.deadline.is_none_or(|deadline| now < deadline) {
                break;
            }
            if request.output.is_empty() {
                let request = self.queries.requests.pop_front().expect("checked above");
                if request.roster {
                    self.roster_failed(now);
                    continue;
                }
                match request.then {
                    // The clear still runs; its audit entry says that the MOTD is unknown.
                    Some(Then::ClearMotd(mut clear)) => {
                        clear.before = Some("Hypixel did not show the MOTD.".into());
                        self.queue_moderation(clear);
                        continue;
                    }
                    Some(Then::Leave(leave, interaction)) => {
                        actions.extend(no_guild_name(&leave, interaction));
                        continue;
                    }
                    None => {}
                }
                actions.push(Action::EditResponse {
                    token: request.reply_token,
                    embed: result_embed(
                        request.definition.title,
                        "Hypixel did not answer.",
                        YELLOW,
                    ),
                });
            } else {
                let output = std::mem::take(&mut request.output);
                actions.extend(self.finish_query(output, now));
            }
        }
        actions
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
