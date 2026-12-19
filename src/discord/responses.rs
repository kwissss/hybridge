use tracing::warn;
use twilight_model::application::command::{CommandOptionChoice, CommandOptionChoiceValue};
use twilight_model::channel::message::component::{Component, Label, TextInput, TextInputStyle};
use twilight_model::channel::message::{AllowedMentions, MessageFlags};
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};
use twilight_model::id::Id;

use super::card;
use super::http::send;
use super::post::Poster;
use crate::bridge::{Card, Interaction, Response};

#[expect(
    deprecated,
    reason = "twilight's TextInput still has the deprecated label field, and a literal must set it"
)]
fn text_input() -> Component {
    Component::TextInput(TextInput {
        custom_id: "value".into(),
        id: None,
        label: None,
        max_length: Some(64),
        min_length: Some(1),
        placeholder: None,
        required: Some(true),
        style: TextInputStyle::Short,
        value: None,
    })
}

impl Poster {
    pub async fn respond(&self, interaction: Interaction, response: Response) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let response = match response {
            Response::Deferred { ephemeral } => InteractionResponse {
                kind: InteractionResponseType::DeferredChannelMessageWithSource,
                data: Some(InteractionResponseData {
                    flags: ephemeral.then_some(MessageFlags::EPHEMERAL),
                    ..InteractionResponseData::default()
                }),
            },
            Response::Modal {
                id,
                title,
                label,
                description,
            } => InteractionResponse {
                kind: InteractionResponseType::Modal,
                data: Some(InteractionResponseData {
                    components: Some(vec![Component::Label(Label {
                        component: Box::new(text_input()),
                        description: Some(description),
                        id: None,
                        label,
                    })]),
                    custom_id: Some(id),
                    title: Some(title),
                    ..InteractionResponseData::default()
                }),
            },
            Response::UpdateCard(card) => InteractionResponse {
                kind: InteractionResponseType::UpdateMessage,
                data: Some(card::response_data(&card, self.head(&card).await)),
            },
            Response::PrivateCard(card) => InteractionResponse {
                kind: InteractionResponseType::ChannelMessageWithSource,
                data: Some(InteractionResponseData {
                    flags: Some(MessageFlags::IS_COMPONENTS_V2 | MessageFlags::EPHEMERAL),
                    ..card::response_data(&card, self.head(&card).await)
                }),
            },
            Response::Card(card) => InteractionResponse {
                kind: InteractionResponseType::ChannelMessageWithSource,
                data: Some(card::response_data(&card, self.head(&card).await)),
            },
            Response::Suggestions(names) => InteractionResponse {
                kind: InteractionResponseType::ApplicationCommandAutocompleteResult,
                data: Some(InteractionResponseData {
                    choices: Some(
                        names
                            .into_iter()
                            .map(|name| CommandOptionChoice {
                                name: name.clone(),
                                name_localizations: None,
                                value: CommandOptionChoiceValue::String(name),
                            })
                            .collect(),
                    ),
                    ..InteractionResponseData::default()
                }),
            },
            Response::Unchanged => InteractionResponse {
                kind: InteractionResponseType::DeferredUpdateMessage,
                data: None,
            },
        };
        let result = send(
            &self.client,
            self.client.interaction(application_id).create_response(
                Id::from(interaction.id),
                &interaction.token,
                &response,
            ),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer a slash command");
        }
    }

    // Discord's loading state on the pressed message, which a later edit replaces.
    pub async fn defer_update(&self, interaction: Interaction) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let response = InteractionResponse {
            kind: InteractionResponseType::DeferredUpdateMessage,
            data: None,
        };
        let result = send(
            &self.client,
            self.client.interaction(application_id).create_response(
                Id::from(interaction.id),
                &interaction.token,
                &response,
            ),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer a pressed button");
        }
    }

    pub async fn edit_response(&self, token: &str, card: &Card) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let (components, attachments) = self.draw(card, true).await;
        // twilight checks the components against the flags set before them.
        let result = send(
            &self.client,
            self.client
                .interaction(application_id)
                .update_response(token)
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .allowed_mentions(Some(&AllowedMentions::default()))
                .components(Some(&components))
                .attachments(&attachments),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer a slash command");
        }
    }
}
