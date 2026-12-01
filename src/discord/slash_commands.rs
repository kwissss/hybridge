use tracing::warn;
use twilight_http::Client;
use twilight_model::application::command::{
    Command, CommandOption, CommandOptionChoice, CommandOptionChoiceValue, CommandOptionType,
    CommandType,
};
use twilight_model::application::interaction::application_command::{
    CommandDataOption, CommandOptionValue,
};
use twilight_model::guild::Permissions;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker};

use crate::bridge::{Argument, Definition, Kind, all_commands};

// A definition named "motd add" is the subcommand "add" of the Discord command "motd".
const GROUPS: [(&str, &str); 1] = [("motd", "Show or change the guild's MOTD")];

// A command with subcommands cannot run alone, so /config takes its area as a choice.
const CONFIG_AREAS: [(&str, &str); 6] = [
    (
        "channels",
        "Channels: guild chat, officer chat, log, guild notifications",
    ),
    ("access", "Access: officer and admin roles"),
    (
        "roles",
        "Role sync: verified, guild member, and rank roles, nicknames, auto-link",
    ),
    ("relay", "Relay: command prefix, links, filtered words"),
    ("notifications", "Guild notifications"),
    ("hypixel", "Hypixel API key"),
];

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
    let mut commands: Vec<Command> = all_commands()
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
        let subcommands = all_commands()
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
    let area = CommandOption {
        choices: Some(
            CONFIG_AREAS
                .iter()
                .map(|(value, name)| CommandOptionChoice {
                    name: (*name).into(),
                    name_localizations: None,
                    value: CommandOptionChoiceValue::String((*value).into()),
                })
                .collect(),
        ),
        required: Some(false),
        ..option(
            "area",
            "The area to open, or none for the overview",
            CommandOptionType::String,
            None,
        )
    };
    // Discord shows /config only to members with Manage Server, until the server changes it.
    commands.push(Command {
        default_member_permissions: Some(Permissions::MANAGE_GUILD),
        ..command("config", "Open the settings panel", vec![area])
    });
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
            let kind = match argument.kind {
                Kind::Text => CommandOptionType::String,
                Kind::Flag => CommandOptionType::Boolean,
                Kind::Member => CommandOptionType::User,
            };
            CommandOption {
                max_length: (argument.kind == Kind::Text).then_some(argument.max_length),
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
    let Some(definition) = all_commands().find(|definition| definition.name == name) else {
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
                    CommandOptionValue::User(id) => Some(id.to_string()),
                    _ => None,
                })
                .unwrap_or_default()
        })
        .collect()
}
