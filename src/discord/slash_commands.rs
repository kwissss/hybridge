use std::num::NonZeroU64;
use std::time::Duration;

use tokio::time::timeout;
use twilight_http::response::DeserializeBodyErrorType::Deserializing;
use twilight_model::application::command::{
    Command, CommandOption, CommandOptionChoice, CommandOptionChoiceValue, CommandOptionType,
    CommandType,
};
use twilight_model::application::interaction::application_command::{
    CommandDataOption, CommandOptionValue,
};
use twilight_model::id::Id;

use super::http::send;
use super::post::Poster;
use super::retries::{Failure, failure, retried};
use crate::bridge::{Argument, CONFIG, Definition, Kind, config_areas, slash_commands};
use crate::telemetry;

// twilight's own timeout ends at the headers of an answer, and a body that never ends would hold up
// the queue of slash commands for good.
const BODY_TIMEOUT: Duration = Duration::from_secs(10);

impl Poster {
    // Commands for one server appear at once, unlike global commands. Discord can hold a set back
    // for many minutes, also one that changes nothing, so only a change is set. False when a call
    // failed and Discord did not refuse it, so a later call can work.
    pub async fn set_commands(&self, server: NonZeroU64, shown: bool, raw: bool) -> bool {
        let Some(application) = self.application.id().await else {
            return false;
        };
        let commands = &if shown { commands(raw) } else { Vec::new() };
        let client = &self.client.interaction(application);
        let read = retried(|| async move {
            // Without its localizations, a command that has some would differ at every start.
            let request = (client.guild_commands(Id::from(server))).with_localizations(true);
            send(&self.client, request).await
        })
        .await;
        let listed = match read {
            Ok(response) => timeout(BODY_TIMEOUT, response.models()).await,
            Err(err) => {
                telemetry::warn_failed!(err, "cannot read the slash commands");
                return failure(err.kind()) == Failure::Refused;
            }
        };
        match listed {
            Ok(Ok(listed)) if same_commands(commands, &listed) => return true,
            Ok(Ok(_)) => {}
            // Each later read would fail the same way, and a set needs no list.
            Ok(Err(err)) if matches!(err.kind(), Deserializing) => {
                telemetry::log_error!(
                    warn,
                    err,
                    "cannot compare the slash commands, so they are set"
                );
            }
            Ok(Err(err)) => {
                telemetry::warn_failed!(err, "cannot read the slash commands");
                return false;
            }
            Err(_) => {
                let err = "the list of Discord did not end in time";
                telemetry::warn_failed!(err, "cannot read the slash commands");
                return false;
            }
        }
        let set = retried(|| async move {
            let request = client.set_guild_commands(Id::from(server), commands);
            send(&self.client, request).await
        })
        .await;
        let Err(err) = set else {
            return true;
        };
        telemetry::warn_failed!(err, shown, "cannot set the slash commands");
        failure(err.kind()) == Failure::Refused
    }
}

// Members see the order of the options and of their choices, but not that of the commands.
pub(super) fn same_commands(ours: &[Command], listed: &[Command]) -> bool {
    let sorted = |commands: &[Command]| {
        let mut commands: Vec<_> = commands.iter().cloned().map(comparable).collect();
        commands.sort_by(|one, other| one.name.cmp(&other.name));
        commands
    };
    sorted(ours) == sorted(listed)
}

// Discord adds the IDs and the version, and it leaves out some fields that have their default.
fn comparable(command: Command) -> Command {
    let options = command.options.into_iter().map(|option| CommandOption {
        autocomplete: Some(option.autocomplete.unwrap_or_default()),
        required: Some(option.required.unwrap_or_default()),
        ..option
    });
    Command {
        application_id: None,
        guild_id: None,
        id: None,
        nsfw: Some(command.nsfw.unwrap_or_default()),
        options: options.collect(),
        version: Id::new(1),
        ..command
    }
}

#[expect(
    deprecated,
    reason = "twilight's Command still has the deprecated dm_permission field, and a literal must set it"
)]
pub(super) fn commands(raw: bool) -> Vec<Command> {
    let command = |name: &str, description: &str, options: Vec<CommandOption>| Command {
        application_id: None,
        contexts: None,
        default_member_permissions: None,
        description: description.into(),
        description_localizations: None,
        dm_permission: None,
        guild_id: None,
        id: None,
        integration_types: None,
        kind: CommandType::ChatInput,
        name: name.into(),
        name_localizations: None,
        nsfw: None,
        options,
        // Discord sets the version, so any value works on creation.
        version: Id::new(1),
    };
    let mut commands: Vec<Command> = slash_commands(raw)
        .map(|definition| {
            command(
                definition.name,
                definition.description,
                arguments_of(definition),
            )
        })
        .collect();
    // A command with subcommands cannot run alone, so /config takes its area as a choice.
    let area = CommandOption {
        choices: Some(
            config_areas()
                .map(|(value, name)| choice(value, &name))
                .collect(),
        ),
        required: Some(false),
        ..option(
            "area",
            "The area to open, or none for the overview",
            CommandOptionType::String,
        )
    };
    // Officers open /config too, and Discord knows no officer permission, so every member sees it.
    commands.push(command(
        CONFIG,
        "Open the panel for the guild and the settings",
        vec![area],
    ));
    commands
}

fn arguments_of(definition: &Definition) -> Vec<CommandOption> {
    definition
        .arguments
        .iter()
        .map(|argument: &Argument| {
            let kind = match argument.kind {
                Kind::Text
                | Kind::Choice(_)
                | Kind::GuildMember
                | Kind::Rank
                | Kind::Rest
                | Kind::RankFilter
                | Kind::Word(_)
                | Kind::DurationAndRest => CommandOptionType::String,
                Kind::Flag => CommandOptionType::Boolean,
                Kind::Member => CommandOptionType::User,
            };
            let text = matches!(
                argument.kind,
                Kind::Text
                    | Kind::GuildMember
                    | Kind::Rank
                    | Kind::Rest
                    | Kind::RankFilter
                    | Kind::Word(_)
                    | Kind::DurationAndRest
            );
            let choices = match argument.kind {
                Kind::Choice(values) => Some(values.iter().map(|value| choice(value, value))),
                _ => None,
            };
            CommandOption {
                choices: choices.map(Iterator::collect),
                // Suggestions leave the option open, so it still takes a name outside the guild.
                autocomplete: Some(matches!(argument.kind, Kind::GuildMember | Kind::Rank)),
                max_length: text.then_some(argument.max_length),
                required: Some(argument.required),
                ..option(argument.name, argument.description, kind)
            }
        })
        .collect()
}

fn choice(value: &str, name: &str) -> CommandOptionChoice {
    CommandOptionChoice {
        name: name.into(),
        name_localizations: None,
        value: CommandOptionChoiceValue::String(value.into()),
    }
}

fn option(name: &str, description: &str, kind: CommandOptionType) -> CommandOption {
    CommandOption {
        autocomplete: None,
        channel_types: None,
        choices: None,
        description: description.into(),
        description_localizations: None,
        kind,
        max_length: None,
        max_value: None,
        min_length: None,
        min_value: None,
        name: name.into(),
        name_localizations: None,
        options: None,
        file_types: None,
        required: None,
    }
}

// Discord may send the options in any order, so they follow the definition. A missing
// optional argument is an empty text.
pub fn arguments(name: &str, options: &[CommandDataOption]) -> Vec<String> {
    // /config takes its area as its one option.
    let Some(definition) = slash_commands(true).find(|definition| definition.name == name) else {
        return options
            .iter()
            .filter_map(|option| match &option.value {
                CommandOptionValue::String(value) => Some(value.clone()),
                _ => None,
            })
            .collect();
    };
    definition
        .arguments
        .iter()
        .map(|argument| {
            options
                .iter()
                .find_map(|option| match &option.value {
                    _ if option.name != argument.name => None,
                    CommandOptionValue::String(value) => Some(value.clone()),
                    CommandOptionValue::Boolean(value) => Some(value.to_string()),
                    CommandOptionValue::User(id) => Some(id.to_string()),
                    _ => None,
                })
                .unwrap_or_default()
        })
        .collect()
}

// The option that the member types into, and what they typed so far.
pub fn focused(options: &[CommandDataOption]) -> Option<(String, String)> {
    options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(typed, _) => Some((option.name.clone(), typed.clone())),
        _ => None,
    })
}
