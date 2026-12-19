use std::time::{Duration, Instant};

use super::online::ONLINE;
use super::{Definition, GUILD_MEMBER, Level, Run, guild};
use crate::bridge::cards::{GREEN, RED, YELLOW};
use crate::bridge::chat_line::{self, ClassifiedLine};
use crate::bridge::commands::{self};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::officer_actions::{OfficerAction, Reply};
use crate::bridge::runner::{NO_ANSWER, Outcome, Owner, Read, Reader};
use crate::bridge::{Action, Card, Core, Interaction, Response, commands::replies};

const fn query(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    level: Level,
    line: &'static str,
) -> Definition {
    Definition {
        name,
        aliases: &[],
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
    arguments: &[GUILD_MEMBER],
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

// The bridge reads its own permissions with this query, which no member runs.
const MY_PERMISSIONS: Definition = query(
    "mypermissions",
    "Permissions",
    "List the permissions of the bridge account's rank",
    Level::Officer,
    "g mypermissions",
);

// A card shows at most 4000 characters, and the title needs some of them.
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
    Leave(Box<OfficerAction>, Interaction),
    // The bridge learns which guild permissions its rank has.
    Permissions,
}

pub(in crate::bridge) struct QueryRequest {
    definition: &'static Definition,
    reply_token: String,
    line: String,
    then: Option<Then>,
    // The member list, which no member asked for.
    member_list: bool,
}

impl QueryRequest {
    fn new(definition: &'static Definition, line: String, then: Option<Then>) -> Self {
        Self {
            definition,
            reply_token: String::new(),
            line,
            then,
            member_list: false,
        }
    }
}

// A query's output as it comes in.
#[derive(Default)]
pub(in crate::bridge) struct Output {
    // Hypixel frames the output with dashed lines, which arrive one by one or in one packet.
    open: bool,
    lines: Vec<String>,
    // The members with an online dot in the member list.
    online: Vec<String>,
    // The closing frame came, so no line of the output is missing.
    whole: bool,
}

impl Output {
    pub(in crate::bridge) fn came(&self) -> bool {
        !self.lines.is_empty()
    }

    // The runner offers only a line that may answer, so officer chat never shows in a public
    // answer.
    pub(in crate::bridge) fn read(&mut self, line: &ClassifiedLine) -> Option<Read> {
        // Only the dot's color shows whether a member is online.
        let online = chat_line::online_members(&line.text, &line.colors);
        let parts: Vec<&str> = line.text.lines().map(str::trim_end).collect();
        if parts.len() > 1
            && let Some(title) = chat_line::frame(parts[0])
        {
            self.online.extend(online);
            self.whole = parts[1..]
                .iter()
                .any(|part| chat_line::frame(part).is_some());
            self.lines = std::iter::once(title)
                .chain(
                    parts[1..]
                        .iter()
                        .copied()
                        .take_while(|part| chat_line::frame(part).is_none()),
                )
                .map(String::from)
                .collect();
            return Some(self.done());
        }
        let trimmed = line.text.trim();
        if let Some(title) = chat_line::frame(trimmed) {
            if !self.open {
                self.open = true;
                self.lines.push(title.to_string());
                return Some(Read::More);
            }
            self.whole = true;
            return Some(self.done());
        }
        if self.open {
            self.online.extend(online);
            self.lines.push(line.text.trim_end().to_string());
            return Some(Read::More);
        }
        let single = NOTHING_TO_SHOW
            .iter()
            .any(|answer| trimmed.starts_with(answer))
            || replies::rejects(trimmed);
        single.then(|| {
            self.lines = vec![trimmed.to_string()];
            self.done()
        })
    }

    fn done(&mut self) -> Read {
        Read::Done(Outcome::Output(std::mem::take(self)))
    }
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
                response: Response::PrivateCard(commands::failure_card(definition.title, text)),
            }]
        };
        if !self.connections.minecraft() {
            return refuse(NOT_CONNECTED);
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
            reply_token: interaction.token.clone(),
            ..QueryRequest::new(definition, line, None)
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
        self.push_query(QueryRequest::new(&MOTD_LIST, line, Some(Then::ShowMotd)));
    }

    pub(in crate::bridge) fn query_member_list(&mut self, first: bool) {
        let line = "g members".to_string();
        let request = QueryRequest {
            member_list: true,
            ..QueryRequest::new(&ONLINE, line, None)
        };
        if first {
            let reader = Reader::Output(Output::default());
            self.run_first(request.line.clone(), reader, Owner::Query(request));
        } else {
            self.push_query(request);
        }
    }

    // Hypixel's guild info starts with the guild's name, which the /leave confirmation shows.
    pub(in crate::bridge) fn look_up_guild_then_leave(
        &mut self,
        leave: OfficerAction,
        interaction: Interaction,
    ) {
        let line = "g info".to_string();
        let then = Some(Then::Leave(Box::new(leave), interaction));
        self.push_query(QueryRequest::new(&GUILD_INFO, line, then));
    }

    pub(in crate::bridge) fn read_permissions(&mut self) {
        let line = "g mypermissions".to_string();
        let request = QueryRequest::new(&MY_PERMISSIONS, line, Some(Then::Permissions));
        self.push_query(request);
    }

    pub(in crate::bridge) fn query_slots(&mut self) {
        let line = "g info".to_string();
        self.push_query(QueryRequest::new(&GUILD_INFO, line, Some(Then::FreeSlots)));
    }

    fn push_query(&mut self, request: QueryRequest) {
        let reader = Reader::Output(Output::default());
        self.run_in_game(request.line.clone(), reader, Owner::Query(request));
    }

    fn finish_query(&mut self, request: QueryRequest, output: Output, now: Instant) -> Vec<Action> {
        let lines: Vec<&str> = output
            .lines
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        if request.member_list {
            self.guild_listed(&lines);
            return self.member_list_read(&lines, output.online, now);
        }
        if let Some(Then::ShowMotd) = request.then {
            return self.motd_listed(Ok(&lines));
        }
        if let Some(Then::Permissions) = request.then {
            if !output.whole {
                return vec![];
            }
            return self.permissions_listed(&lines, now);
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
            leave.question = Some(guild::leave_question(&guild, ""));
            leave.player = guild;
            return self.pass_gates(*leave, Reply::Deferred(interaction), now);
        }
        vec![Action::EditResponse {
            token: request.reply_token,
            card: Card::titled(request.definition.title, &text, GREEN),
        }]
    }

    pub(in crate::bridge) fn query_answered(
        &mut self,
        request: QueryRequest,
        outcome: Outcome,
        now: Instant,
    ) -> Vec<Action> {
        if let Outcome::Output(output) = outcome {
            return self.finish_query(request, output, now);
        }
        if request.member_list {
            return self.member_list_failed(now);
        }
        match request.then {
            Some(Then::ShowMotd) => self.motd_listed(Err(NO_ANSWER)),
            Some(Then::FreeSlots) => self.slots_read(&[], now),
            Some(Then::Leave(leave, interaction)) => no_guild_name(&leave, interaction),
            Some(Then::Permissions) => vec![],
            None => vec![Action::EditResponse {
                token: request.reply_token,
                card: Card::titled(request.definition.title, NO_ANSWER, YELLOW),
            }],
        }
    }
}

fn no_guild_name(leave: &OfficerAction, interaction: Interaction) -> Vec<Action> {
    let text = "Hypixel didn't send the guild's name. Run /leave again.";
    vec![
        Action::EditResponse {
            token: interaction.token,
            card: commands::failure_card(leave.definition.title, text),
        },
        leave.audit(text, RED),
    ]
}
