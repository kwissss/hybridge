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

use crate::bridge::COMMANDS;

// twilight's Command still has the deprecated dm_permission field, and a literal must set it.
#[allow(deprecated)]
pub async fn register_commands(
    client: &Client,
    application_id: Id<ApplicationMarker>,
    guild: Id<GuildMarker>,
) {
    let commands: Vec<Command> = COMMANDS
        .iter()
        .map(|definition| Command {
            application_id: None,
            contexts: None,
            default_member_permissions: None,
            description: definition.description.into(),
            description_localizations: None,
            dm_permission: None,
            guild_id: None,
            id: None,
            integration_types: None,
            kind: CommandType::ChatInput,
            name: definition.name.into(),
            name_localizations: None,
            nsfw: None,
            options: definition
                .arguments
                .iter()
                .map(|argument| CommandOption {
                    autocomplete: None,
                    channel_types: None,
                    choices: None,
                    description: argument.description.into(),
                    description_localizations: None,
                    kind: CommandOptionType::String,
                    max_length: Some(argument.max_length),
                    max_value: None,
                    min_length: None,
                    min_value: None,
                    name: argument.name.into(),
                    name_localizations: None,
                    options: None,
                    file_types: None,
                    required: Some(true),
                })
                .collect(),
            // Discord sets the version, so any value works on creation.
            version: Id::new(1),
        })
        .collect();
    let result = client
        .interaction(application_id)
        .set_guild_commands(guild, &commands)
        .await;
    if let Err(err) = result {
        warn!(error = %err, "cannot register the slash commands");
    }
}

// Discord may send the options in any order, so they follow the definition.
pub fn arguments(name: &str, options: &[CommandDataOption]) -> Vec<String> {
    let Some(definition) = COMMANDS.iter().find(|definition| definition.name == name) else {
        return Vec::new();
    };
    definition
        .arguments
        .iter()
        .filter_map(|argument| {
            options.iter().find_map(|option| match &option.value {
                CommandOptionValue::String(value) if option.name == argument.name => {
                    Some(value.clone())
                }
                _ => None,
            })
        })
        .collect()
}
