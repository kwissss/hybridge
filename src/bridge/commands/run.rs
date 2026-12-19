use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::{Invocation, Run};
use crate::bridge::officer_actions::{Asker, Reply};
use crate::bridge::{
    Action, Caller, CooldownOwner, Core, DiscordMessage, Interaction, Level, MentionNames,
    MessageRef, Requester, Response, SlashCommand, commands, in_game,
};

impl Core {
    pub(in crate::bridge) fn run_command(
        &mut self,
        definition: &'static commands::Definition,
        arguments: Vec<String>,
        caller: Caller,
        requester: Requester,
        level: Level,
        now: Instant,
    ) -> Vec<Action> {
        if self.cooling_down(&caller, definition, now) {
            // A refused game command gets no reply, so it cannot flood guild chat.
            return match requester {
                Requester::Game(_) => vec![],
                Requester::Slash(interaction, _) => vec![Action::Respond {
                    interaction,
                    response: Response::PrivateCard(commands::failure_card(
                        definition.title,
                        &format!(
                            "Wait a few seconds before you use /{} again.",
                            definition.name
                        ),
                    )),
                }],
            };
        }
        self.cooldowns.retain(|(_, name), last| {
            let cooldown = commands::find(name).map_or(Duration::ZERO, |found| found.cooldown);
            now.duration_since(*last) < cooldown
        });
        self.cooldowns
            .insert((cooldown_owner(&caller), definition.name), now);
        let argument = arguments.first().cloned();
        match &definition.run {
            Run::Answer(run) | Run::Private(run) | Run::Discord(run) => run(
                self,
                Invocation {
                    arguments,
                    caller,
                    requester,
                    level,
                    username: String::new(),
                    display_name: String::new(),
                },
                now,
            ),
            // Queries are slash commands only, because their output spans many lines.
            Run::Query(_) => match requester {
                Requester::Slash(interaction, _) => {
                    self.start_query(definition, argument, interaction)
                }
                Requester::Game(_) => vec![],
            },
            // Officer actions start on Discord, which names the officer.
            Run::Guild(_) | Run::Officer(_) => match requester {
                Requester::Game(chat) => {
                    let prefix = self.settings.command_prefix();
                    let text = format!("Use {prefix}{} in Discord.", definition.name);
                    self.reply_in_game(chat, text, now)
                }
                Requester::Slash(..) => vec![],
            },
        }
    }

    pub(in crate::bridge) fn cooling_down(
        &self,
        caller: &Caller,
        definition: &commands::Definition,
        now: Instant,
    ) -> bool {
        self.cooldowns
            .get(&(cooldown_owner(caller), definition.name))
            .is_some_and(|last| now.duration_since(*last) < definition.cooldown)
    }

    pub(in crate::bridge) fn prefix_command(
        &self,
        text: &str,
        works: fn(&commands::Definition) -> bool,
    ) -> Option<(&'static commands::Definition, Vec<String>)> {
        let mut words = text
            .strip_prefix(self.settings.command_prefix())?
            .split(' ');
        let definition = commands::find(words.next()?).filter(|d| works(d))?;
        // The reason of an inactivity notice has spaces, so it takes the rest of the line.
        if definition.name == commands::inactivity::INACTIVITY.name {
            let rest = words.collect::<Vec<_>>().join(" ").trim().to_string();
            return Some((
                definition,
                Some(rest)
                    .filter(|rest| !rest.is_empty())
                    .into_iter()
                    .collect(),
            ));
        }
        // Only text arguments can be written in chat, and the first other kind ends them.
        let mut words = words.filter(|word| !word.is_empty());
        let mut arguments = Vec::new();
        for argument in definition.arguments {
            let word = match argument.kind {
                commands::Kind::Text => words.next().map(String::from),
                commands::Kind::Rank => Some(words.by_ref().collect::<Vec<_>>().join(" "))
                    .filter(|rank| !rank.is_empty()),
                _ => None,
            };
            let Some(word) = word else { break };
            arguments.push(word);
        }
        Some((definition, arguments))
    }

    // An officer command with the prefix from a bridge channel runs as its slash command does,
    // and it answers with a reply to the message.
    pub(in crate::bridge) fn officer_prefix_command(
        &mut self,
        definition: &'static commands::Definition,
        arguments: Vec<String>,
        message: &DiscordMessage,
        now: Instant,
    ) -> Vec<Action> {
        let reply = Reply::Message(MessageRef {
            channel: message.channel,
            message: message.id,
        });
        let name = message.author.display_name.clone();
        let asker = Asker::command(message.user, name, message.roles.clone());
        self.start_moderation(definition, arguments, asker, reply, now)
    }

    // Discord's Administrator permission counts for nothing; only the configured roles do.
    pub(in crate::bridge) fn level_of(&self, roles: &[NonZeroU64]) -> Level {
        if roles
            .iter()
            .any(|role| self.settings.admin_roles().contains(role))
        {
            Level::Admin
        } else if roles
            .iter()
            .any(|role| self.settings.officer_roles().contains(role))
        {
            Level::Officer
        } else {
            Level::Everyone
        }
    }

    // A slash command, or a button or form of the member card, that starts an officer action.
    pub(in crate::bridge) fn start_officer_action(
        &mut self,
        definition: &'static commands::Definition,
        arguments: Vec<String>,
        asker: Asker,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        match definition.run {
            Run::Guild(_) => {
                let reply = Reply::New(interaction);
                self.start_moderation(definition, arguments, asker, reply, now)
            }
            Run::Officer(start) => start(self, arguments, asker, interaction, now),
            Run::Answer(_) | Run::Private(_) | Run::Discord(_) | Run::Query(_) => vec![],
        }
    }

    pub(in crate::bridge) fn slash_command(
        &mut self,
        command: SlashCommand,
        now: Instant,
    ) -> Vec<Action> {
        let SlashCommand {
            interaction,
            name,
            arguments,
            channel,
            user,
            author,
            roles,
        } = command;
        let refusal = |title: &str, text: String| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::PrivateCard(commands::failure_card(title, &text)),
            }]
        };
        let Some(definition) = commands::find(&name) else {
            return refusal(
                "Unknown command",
                format!("Hybridge has no /{name} command."),
            );
        };
        if commands::starts_officer_action(definition) {
            let asker = Asker::command(user, author.display_name, roles);
            return self.start_officer_action(definition, arguments, asker, interaction, now);
        }
        let level = self.level_for(&roles, definition);
        if level < definition.level {
            let card = commands::failure_card("Not allowed", &level_text(definition));
            return vec![Action::Respond {
                interaction,
                response: Response::PrivateCard(card),
            }];
        }
        if let Run::Private(run) = definition.run {
            let invocation = Invocation::on_discord(arguments, user, &author, interaction, level);
            return run(self, invocation, now);
        }
        let caller = Caller::Discord(user);
        let chat = self
            .chat_of(channel)
            .filter(|_| commands::works_in_game(definition) && self.bridge_account.can_speak());
        if let Some(chat) = chat
            && !self.cooling_down(&caller, definition, now)
        {
            let content = std::iter::once(format!("/{name}"))
                .chain(
                    arguments
                        .iter()
                        .zip(definition.arguments)
                        .filter(|(text, argument)| {
                            argument.kind == commands::Kind::Text && !text.is_empty()
                        })
                        .map(|(text, _)| text.clone()),
                )
                .collect::<Vec<_>>()
                .join(" ");
            let message = DiscordMessage {
                id: interaction.id,
                channel,
                user,
                author,
                roles,
                content,
                reply_to: None,
                sticker: false,
                attachments: Vec::new(),
                names: MentionNames::default(),
                server: None,
            };
            let rendered = in_game::render(
                chat,
                &message,
                self.settings.link_encoder(),
                self.settings.filtered_words(),
                None,
            );
            for line in rendered.lines {
                self.send_queue.push(line);
            }
        }
        self.run_command(
            definition,
            arguments,
            caller,
            Requester::Slash(interaction, chat),
            level,
            now,
        )
    }
}

fn cooldown_owner(caller: &Caller) -> CooldownOwner {
    match caller {
        Caller::Discord(member) => CooldownOwner::Member(*member),
        Caller::Game(author) => CooldownOwner::Player(author.uuid),
    }
}

pub(in crate::bridge) fn level_text(definition: &commands::Definition) -> String {
    format!(
        "Only {} can use /{}.",
        definition.level.members(),
        definition.name
    )
}
