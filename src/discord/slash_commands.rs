use tracing::warn;
use twilight_http::Client;
use twilight_model::application::command::{
    Command, CommandOption, CommandOptionChoice, CommandOptionChoiceValue, CommandOptionType,
    CommandType,
};
use twilight_model::application::interaction::application_command::{
    CommandDataOption, CommandOptionValue,
};
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, GuildMarker};

use super::http::send;
use crate::bridge::{Argument, Definition, Kind, all_commands};

// A command with subcommands cannot run alone, so /config takes its area as a choice.
const CONFIG_AREAS: [(&str, &str); 10] = [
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
    ("motd", "MOTD: the guild's message of the day"),
    ("members", "Members: last seen times and links"),
    ("bans", "Bans: players who cannot join the guild"),
    ("joining", "Joining: auto-accept and the waitlist"),
];

#[expect(
    deprecated,
    reason = "twilight's Command still has the deprecated dm_permission field, and a literal must set it"
)]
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
        .map(|definition| {
            command(
                definition.name,
                definition.description,
                arguments_of(definition),
            )
        })
        .collect();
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
        )
    };
    // Officers open /config too, and Discord knows no officer permission, so every member sees it.
    commands.push(command(
        "config",
        "Open the panel for the guild and the settings",
        vec![area],
    ));
    let result = send(
        client,
        client
            .interaction(application_id)
            .set_guild_commands(guild, &commands),
    )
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
                Kind::Text | Kind::GuildMember | Kind::Rank => CommandOptionType::String,
                Kind::Flag => CommandOptionType::Boolean,
                Kind::Member => CommandOptionType::User,
            };
            let text = matches!(argument.kind, Kind::Text | Kind::GuildMember | Kind::Rank);
            CommandOption {
                // Suggestions leave the option open, so it still takes a name outside the guild.
                autocomplete: Some(matches!(argument.kind, Kind::GuildMember | Kind::Rank)),
                max_length: text.then_some(argument.max_length),
                required: Some(argument.required),
                ..option(argument.name, argument.description, kind)
            }
        })
        .collect()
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

// The option that the member types into, and what they typed so far.
pub fn focused(options: &[CommandDataOption]) -> Option<(String, String)> {
    options.iter().find_map(|option| match &option.value {
        CommandOptionValue::Focused(typed, _) => Some((option.name.clone(), typed.clone())),
        _ => None,
    })
}
