use tracing::warn;
use twilight_http::Client;
use twilight_model::application::command::{
    Command, CommandOption, CommandOptionType, CommandType,
};
use twilight_model::application::interaction::application_command::{
    CommandDataOption, CommandOptionValue,
};
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker};

use crate::bridge::{Argument, COMMANDS, Definition};

// A definition named "motd add" is the subcommand "add" of the Discord command "motd".
const GROUPS: [(&str, &str); 1] = [("motd", "Show or change the guild's MOTD")];

// twilight's Command still has the deprecated dm_permission field, and a literal must set it.
#[allow(deprecated)]
pub async fn register_commands(
    client: &Client,
    application_id: Id<ApplicationMarker>,
    guild: Id<GuildMarker>,
) {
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
    let mut commands: Vec<Command> = COMMANDS
        .iter()
        .filter(|definition| !definition.name.contains(' '))
        .map(|definition| {
            command(
                definition.name,
                definition.description,
                arguments_of(definition),
            )
        })
        .collect();
    for (group, description) in GROUPS {
        let subcommands = COMMANDS
            .iter()
            .filter_map(|definition| {
                let name = definition.name.strip_prefix(group)?.strip_prefix(' ')?;
                Some(option(
                    name,
                    definition.description,
                    CommandOptionType::SubCommand,
                    Some(arguments_of(definition)),
                ))
            })
            .collect();
        commands.push(command(group, description, subcommands));
    }
    let result = client
        .interaction(application_id)
        .set_guild_commands(guild, &commands)
        .await;
    if let Err(err) = result {
        warn!(error = %err, "cannot register the slash commands");
    }
}

fn arguments_of(definition: &Definition) -> Vec<CommandOption> {
    definition
        .arguments
        .iter()
        .map(|argument: &Argument| {
            let kind = if argument.flag {
                CommandOptionType::Boolean
            } else {
                CommandOptionType::String
            };
            CommandOption {
                max_length: (!argument.flag).then_some(argument.max_length),
                required: Some(argument.required),
                ..option(argument.name, argument.description, kind, None)
            }
        })
        .collect()
}

fn option(
    name: &str,
    description: &str,
    kind: CommandOptionType,
    options: Option<Vec<CommandOption>>,
) -> CommandOption {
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
        options,
        file_types: None,
        required: None,
    }
}

// A subcommand comes as the command's only option, with the arguments inside it.
pub fn read(name: &str, options: &[CommandDataOption]) -> (String, Vec<String>) {
    let (name, options) = match options {
        [
            CommandDataOption {
                name: subcommand,
                value: CommandOptionValue::SubCommand(inner),
            },
        ] => (format!("{name} {subcommand}"), inner.as_slice()),
        _ => (name.to_string(), options),
    };
    (name.clone(), arguments(&name, options))
}

// Discord may send the options in any order, so they follow the definition. A missing
// optional argument is an empty text.
fn arguments(name: &str, options: &[CommandDataOption]) -> Vec<String> {
    let Some(definition) = COMMANDS.iter().find(|definition| definition.name == name) else {
        return Vec::new();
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
                    _ => None,
                })
                .unwrap_or_default()
        })
        .collect()
}
