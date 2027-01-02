use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::profile_lookups::take_profile;
use super::unban::UNBAN;
use super::{Invocation, ModerationCommand, Run};
use crate::bridge::mentions::mention;
use crate::bridge::officer_actions::Asker;
use crate::bridge::officer_replies::Reply;
use crate::bridge::setting_fields::set_on_host;
use crate::bridge::{
    Action, Caller, CommandAnswer, CooldownOwner, Core, DiscordMessage, Key, Level, MentionNames,
    MessageRef, Requester, Response, SlashCommand, commands, durations, in_game,
};

impl Core {
    pub(in crate::bridge) fn run_command(
        &mut self,
        invocation: Invocation,
        now: Instant,
    ) -> Vec<Action> {
        let definition = invocation.definition;
        if let Some(refusal) =
            self.start_use(definition, &invocation.caller, &invocation.requester, now)
        {
            return refusal;
        }
        match &definition.run {
            Run::Answer(run) | Run::Chat(run) => match self.with_mentioned(invocation) {
                Ok(invocation) => run(self, invocation, now),
                Err(refusal) => refusal,
            },
            Run::Private(run) | Run::Discord(run) => run(self, invocation, now),
            // Queries are slash commands only, because their output spans many lines.
            Run::Query(_) => {
                let argument = invocation.arguments.into_iter().next();
                self.start_query(definition, argument, invocation.requester)
            }
            // Officer actions start on Discord, which names the officer.
            Run::Guild(_) | Run::Officer(_) => {
                let prefix = self.settings.command_prefix();
                let text = format!("Use {prefix}{} in Discord.", definition.name);
                self.answer(invocation.requester, CommandAnswer::in_game(text))
            }
        }
    }

    // Starts the cooldown of the command, or gives the answer while the last one still runs.
    pub(in crate::bridge) fn start_use(
        &mut self,
        definition: &commands::Definition,
        caller: &Caller,
        requester: &Requester,
        now: Instant,
    ) -> Option<Vec<Action>> {
        if self.cooling_down(caller, definition.name, now) {
            // A refused game command gets no reply, so it cannot flood guild chat.
            let card = commands::failure_card(
                definition.title,
                &format!(
                    "Wait a few seconds before you use /{} again.",
                    definition.name
                ),
            );
            let refusal = CommandAnswer::on_discord(card).private();
            return Some(self.answer(requester.clone(), refusal));
        }
        self.start_cooldown(caller, definition.name, definition.cooldown, now);
        None
    }

    pub(in crate::bridge) fn cooling_down(
        &self,
        caller: &Caller,
        command: &'static str,
        now: Instant,
    ) -> bool {
        self.cooldowns
            .get(&(cooldown_owner(caller), command))
            .is_some_and(|until| now < *until)
    }

    pub(in crate::bridge) fn start_cooldown(
        &mut self,
        caller: &Caller,
        command: &'static str,
        cooldown: Duration,
        now: Instant,
    ) {
        self.cooldowns.retain(|_, until| now < *until);
        self.cooldowns
            .insert((cooldown_owner(caller), command), now + cooldown);
    }

    pub(super) fn end_cooldown(&mut self, caller: &Caller, command: &'static str) {
        self.cooldowns.remove(&(cooldown_owner(caller), command));
    }

    // The command that the text names, the argument that its name is, and the words after it.
    fn named_command<'a>(
        &self,
        text: &'a str,
    ) -> Option<(
        &'static commands::Definition,
        Option<&'static str>,
        Vec<&'a str>,
    )> {
        let text = text.strip_prefix(self.settings.command_prefix())?;
        let mut words = without_padding(text).split(' ');
        let (first, mut named) = commands::typed(without_signs(words.next()?))?;
        let mut words = words.filter(|word| !word.is_empty()).peekable();
        let second = (words.peek()).and_then(|word| first.with_second_word(without_signs(word)));
        if let Some(second) = second
            && let Some(word) = words.next()
        {
            named = second.choice(without_signs(word));
        }
        Some((second.unwrap_or(first), named, words.collect()))
    }

    // The trace note names a command also when it does not run, so the traces show what members
    // look for.
    pub(in crate::bridge) fn note_prefix_command(&mut self, text: &str) {
        self.trace.command = match self.named_command(text) {
            Some((definition, ..)) => Some(definition.name),
            None => (text.strip_prefix(self.settings.command_prefix()))
                .filter(|rest| rest.starts_with(char::is_alphabetic))
                .and_then(|rest| without_padding(rest).split(' ').next())
                .map(|name| commands::fixed_name(without_signs(name))),
        };
    }

    pub(in crate::bridge) fn prefix_command(
        &self,
        text: &str,
        works: fn(&commands::Definition) -> bool,
    ) -> Option<(
        &'static commands::Definition,
        Vec<String>,
        Option<&'static str>,
    )> {
        let (definition, named, mut words) = self.named_command(text)?;
        if !works(definition) || !definition.is_on(&self.settings) {
            return None;
        }
        let profile = (definition.takes_profile)
            .then(|| take_profile(&mut words))
            .flatten();
        if definition.word_first {
            player_first(definition, &mut words);
        }
        let mut words = words.into_iter();
        // Only text arguments can be written in chat, and the first other kind ends them.
        let mut arguments: Vec<String> = named.into_iter().map(String::from).collect();
        for argument in &definition.arguments[arguments.len()..] {
            let word = match argument.kind {
                commands::Kind::Player => words
                    .next()
                    .map(|word| match mention(word) {
                        Some(member) => format!("<@{member}>"),
                        None => without_signs(word).to_string(),
                    })
                    .filter(|word| !word.is_empty()),
                commands::Kind::Text | commands::Kind::Choice(_) => words
                    .next()
                    .map(|word| without_signs(word).to_string())
                    .filter(|word| !word.is_empty()),
                commands::Kind::Word(known) => words
                    .next()
                    .map(|word| without_signs(word).to_string())
                    .filter(|word| is_one_of(known, word)),
                commands::Kind::RankFilter => {
                    let rest = words.by_ref().collect::<Vec<_>>().join(" ");
                    (self.guild_ranks().typed(&rest)).filter(|rank| !rank.is_empty())
                }
                commands::Kind::Rank | commands::Kind::Rest => {
                    Some(words.by_ref().collect::<Vec<_>>().join(" "))
                        .filter(|text| !text.is_empty())
                }
                commands::Kind::Sum => text.split_once(' ').map(|(_, sum)| sum.to_string()),
                commands::Kind::DurationAndRest => {
                    let rest = words.by_ref().collect::<Vec<_>>().join(" ");
                    let (length, rest) = durations::split(&rest);
                    arguments.extend([length, rest]);
                    break;
                }
                _ => None,
            };
            let Some(word) = word else { break };
            arguments.push(word);
        }
        Some((definition, arguments, profile))
    }

    // Why the command does not run while its setting is off.
    pub(in crate::bridge) fn switched_off(
        &self,
        definition: &commands::Definition,
    ) -> Option<String> {
        let key = definition.off_key(&self.settings)?;
        Some(self.off_on_discord(key))
    }

    pub(super) fn off_on_discord(&self, key: Key) -> String {
        let (off, them) = off(key);
        match self.settings.locked(key) {
            Some(variable) => format!("{off} {}", set_on_host(variable)),
            None => format!("{off} An admin can turn {them} on in /config."),
        }
    }

    // The variable of the host concerns nobody in the game.
    pub(super) fn off_in_game(key: Key) -> String {
        let (off, them) = off(key);
        format!("{off} An admin can turn {them} on.")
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
        let command = ModerationCommand {
            definition,
            arguments,
            player: None,
            asker: Asker::command(message.user, name, message.roles.clone()),
            reply,
            names: Some(message.names.clone()),
        };
        self.start_moderation(command, now)
    }

    // Discord's Administrator permission counts for nothing; only the configured users and roles do.
    pub(in crate::bridge) fn level_of(&self, user: NonZeroU64, roles: &[NonZeroU64]) -> Level {
        if self.settings.admin_users().contains(&user)
            || roles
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
        command: ModerationCommand,
        now: Instant,
    ) -> Vec<Action> {
        match command.definition.run {
            Run::Guild(_) => self.start_moderation(command, now),
            Run::Officer(start) => start(self, command, now),
            Run::Answer(_) | Run::Chat(_) | Run::Private(_) | Run::Discord(_) | Run::Query(_) => {
                vec![]
            }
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
            ..
        } = command;
        let refusal = |title: &str, text: String| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::PrivateCard(commands::failure_card(title, &text)),
            }]
        };
        let Some(definition) =
            commands::slash(self.settings.raw_commands()).find(|command| command.name == name)
        else {
            return refusal(
                "Unknown command",
                format!("Hybridge has no /{name} command."),
            );
        };
        if let Some(text) = self.switched_off(definition) {
            return refusal(definition.title, text);
        }
        if commands::starts_officer_action(definition) {
            let command = ModerationCommand {
                definition,
                arguments,
                player: None,
                asker: Asker::command(user, author.display_name, roles),
                reply: Reply::New(interaction),
                names: None,
            };
            return self.start_officer_action(command, now);
        }
        let level = self.level_for(user, &roles, definition);
        if level < definition.level {
            let text = self.level_text(user, &roles, definition);
            let card = match name == UNBAN.name {
                true => self.refusal(text),
                false => commands::failure_card("Not allowed", &text),
            };
            return vec![Action::Respond {
                interaction,
                response: Response::PrivateCard(card),
            }];
        }
        if let Run::Private(run) = definition.run {
            let invocation =
                Invocation::on_discord(definition, arguments, user, &author, interaction, level);
            if !definition.starts_own_cooldown
                && let Some(refusal) =
                    self.start_use(definition, &invocation.caller, &invocation.requester, now)
            {
                return refusal;
            }
            return run(self, invocation, now);
        }
        let caller = Caller::Discord(user);
        let author = self.as_in_game(user, author);
        let names = self.mention_names(&arguments.join(" "), MentionNames::default());
        let (username, display_name) = (author.username.clone(), author.display_name.clone());
        // A ban or a mute that holds for the member, or their missing link, keeps the command and its
        // answer out of the game, as it keeps their messages out.
        let chat = self.chat_of(channel).filter(|_| {
            commands::works_in_game(definition)
                && self.bridge_account.can_speak()
                && self.ban_of(user, now).is_none()
                && self.muted_for(user, now).is_none()
                && !self.lacks_link(user)
        });
        if let Some(chat) = chat
            && !self.cooling_down(&caller, definition.name, now)
        {
            let content = std::iter::once(format!("/{name}"))
                .chain(
                    arguments
                        .iter()
                        .zip(definition.arguments)
                        .filter(|(text, argument)| {
                            matches!(
                                argument.kind,
                                commands::Kind::Text
                                    | commands::Kind::Player
                                    | commands::Kind::Choice(_)
                                    | commands::Kind::Rest
                                    | commands::Kind::RankFilter
                            ) && !text.is_empty()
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
                forwarded: false,
                reply_to: None,
                sticker_names: Vec::new(),
                attachments: Vec::new(),
                voice_message: None,
                poll: None,
                names: names.clone(),
                server: None,
                resent: false,
            };
            let rendered = in_game::render(
                chat,
                &message,
                self.settings.link_encoder(),
                self.settings.filtered_words(),
                None,
            );
            for line in rendered.lines {
                self.send_queue.push_chat(chat, line);
            }
        }
        let invocation = Invocation {
            definition,
            arguments,
            caller,
            requester: Requester::slash(interaction, chat),
            level,
            username,
            display_name,
            names,
            profile: None,
            mentioned: None,
        };
        self.run_command(invocation, now)
    }
}

// "Fun commands are off.", and the word for them in the next sentence.
fn off(key: Key) -> (String, &'static str) {
    let title = key.field().title;
    if title.ends_with('s') {
        (format!("{title} are off."), "them")
    } else {
        (format!("{title} is off."), "it")
    }
}

// Hypixel refuses a message that repeats the last one, so players put dots or other signs after a
// command that they send again. An underscore can be a part of a name.
pub(in crate::bridge) fn without_padding(command: &str) -> &str {
    let mut rest = command.trim_end();
    while let Some(word) = rest.split_whitespace().next_back()
        && let Some(sign) = word.chars().next()
        && is_sign(sign)
        && word.chars().all(|other| other == sign)
    {
        rest = rest[..rest.len() - word.len()].trim_end();
    }
    if rest.ends_with("..") {
        rest = rest.trim_end_matches('.');
    }
    rest
}

// Players put the signs right after a name too.
pub(in crate::bridge) fn without_signs(word: &str) -> &str {
    word.trim_end_matches(is_sign)
}

fn is_sign(character: char) -> bool {
    character.is_ascii_punctuation() && character != '_'
}

pub(in crate::bridge) fn cooldown_owner(caller: &Caller) -> CooldownOwner {
    match caller {
        Caller::Discord(member) => CooldownOwner::Member(*member),
        Caller::Game(author) => CooldownOwner::Player(author.uuid),
    }
}

fn is_one_of(known: &[&str], word: &str) -> bool {
    known.iter().any(|name| name.eq_ignore_ascii_case(word))
}

// Two known words stay as typed, because a player can have the name of one, such as M7.
fn player_first(definition: &commands::Definition, words: &mut [&str]) {
    if let [_, argument, ..] = definition.arguments
        && let commands::Kind::Word(known) = argument.kind
        && let [first, second, ..] = words
        && is_one_of(known, without_signs(first))
        && !without_signs(second).is_empty()
        && !is_one_of(known, without_signs(second))
    {
        std::mem::swap(first, second);
    }
}
