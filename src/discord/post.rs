use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::OnceCell;
use tracing::warn;
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_http::{Client, Response as Posted};
use twilight_model::application::command::{CommandOptionChoice, CommandOptionChoiceValue};
use twilight_model::channel::message::component::{
    ActionRow, Button as DiscordButton, ButtonStyle, Component, Label, TextInput, TextInputStyle,
};
use twilight_model::channel::message::embed::{EmbedAuthor, EmbedField};
use twilight_model::channel::message::{
    AllowedMentions, Embed as DiscordEmbed, Message, MessageFlags,
};
use twilight_model::http::attachment::Attachment;
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;
use twilight_model::util::Timestamp;

use super::card;
use super::http::send;
use crate::bridge::{Button, Card, Embed, Interaction, MessageRef, Response};
use crate::heads::{Head, Heads};

// Discord's server errors and network errors often pass within seconds, so a post gets three
// more tries before it is lost.
const WAITS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

// None when Discord refused the post. A card has no embeds, and its head can come as a file.
pub async fn create_message(
    client: &Client,
    channel: NonZeroU64,
    embeds: &[DiscordEmbed],
    components: Option<&[Component]>,
    card: Option<&[Attachment]>,
    reply: Option<NonZeroU64>,
) -> Option<Posted<Message>> {
    // The default allows no pings, so "@everyone" from the game pings nobody.
    let no_pings = AllowedMentions::default();
    let mut waits = WAITS.iter();
    loop {
        let mut request = client
            .create_message(Id::from(channel))
            .allowed_mentions(Some(&no_pings));
        request = match card {
            // twilight checks the components against the flags set before them.
            Some(attachments) => request
                .flags(MessageFlags::IS_COMPONENTS_V2)
                .attachments(attachments),
            None => request.embeds(embeds),
        };
        if let Some(components) = components {
            request = request.components(components);
        }
        if let Some(message) = reply {
            request = request.reply(Id::from(message));
        }
        let err = match send(client, request).await {
            Ok(posted) => return Some(posted),
            Err(err) => err,
        };
        match waits.next().filter(|_| passes(&err)) {
            Some(wait) => tokio::time::sleep(*wait).await,
            None => {
                warn!(error = %err, "cannot post to Discord");
                return None;
            }
        }
    }
}

async fn message_id(posted: Posted<Message>) -> Option<NonZeroU64> {
    let message = posted.model().await;
    let message = message.inspect_err(|err| warn!(error = %err, "cannot read a post"));
    Some(message.ok()?.id.into_nonzero())
}

fn passes(err: &Error) -> bool {
    match err.kind() {
        ErrorType::RequestError | ErrorType::RequestTimedOut => true,
        ErrorType::Response { status, .. } => status.is_server_error(),
        _ => false,
    }
}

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

fn button_row(buttons: &[Button]) -> Component {
    row_of(buttons, true)
}

pub(super) fn row_of(buttons: &[Button], enabled: bool) -> Component {
    Component::ActionRow(ActionRow {
        components: buttons
            .iter()
            .map(|button| discord_button(button, enabled))
            .collect(),
        id: None,
    })
}

fn embed_data(embed: &Embed) -> InteractionResponseData {
    InteractionResponseData {
        allowed_mentions: Some(AllowedMentions::default()),
        embeds: Some(vec![discord_embed(embed)]),
        ..InteractionResponseData::default()
    }
}

fn discord_button(button: &Button, enabled: bool) -> Component {
    Component::Button(DiscordButton {
        custom_id: Some(button.id.clone()),
        disabled: !enabled,
        emoji: None,
        id: None,
        label: Some(button.label.into()),
        sku_id: None,
        style: if button.danger {
            ButtonStyle::Danger
        } else {
            ButtonStyle::Secondary
        },
        url: None,
    })
}

pub struct Poster {
    client: Arc<Client>,
    application_id: OnceCell<Id<ApplicationMarker>>,
    heads: Heads,
}

impl Poster {
    pub fn new(client: Arc<Client>, heads: Heads) -> Self {
        Self {
            client,
            application_id: OnceCell::new(),
            heads,
        }
    }

    async fn head(&self, card: &Card) -> Head {
        match &card.head {
            Some(player) => self.heads.of(player, card.head_uuid.as_deref()).await,
            None => Head::Missing,
        }
    }

    pub async fn post(
        &self,
        channel: NonZeroU64,
        embeds: &[Embed],
        buttons: &[Button],
        reply: Option<NonZeroU64>,
    ) -> bool {
        let embeds: Vec<DiscordEmbed> = embeds.iter().map(discord_embed).collect();
        let components = (!buttons.is_empty()).then(|| [button_row(buttons)]);
        let components = components.as_ref().map(|row| row.as_slice());
        create_message(&self.client, channel, &embeds, components, None, reply)
            .await
            .is_some()
    }

    // None when Discord refused the post.
    pub async fn post_buttons(
        &self,
        channel: NonZeroU64,
        embed: &Embed,
        buttons: &[Button],
    ) -> Option<NonZeroU64> {
        let embeds = [discord_embed(embed)];
        // Discord refuses an empty row of buttons.
        let components = (!buttons.is_empty()).then(|| [button_row(buttons)]);
        let posted = create_message(
            &self.client,
            channel,
            &embeds,
            components.as_ref().map(|row| row.as_slice()),
            None,
            None,
        )
        .await?;
        message_id(posted).await
    }

    pub async fn edit_post(&self, message: MessageRef, embed: &Embed) {
        let embeds = [discord_embed(embed)];
        let request = self
            .client
            .update_message(Id::from(message.channel), Id::from(message.message))
            .embeds(Some(&embeds))
            .components(Some(&[]));
        if let Err(err) = send(&self.client, request).await {
            warn!(error = %err, "cannot edit a message");
        }
    }

    pub async fn delete_message(&self, message: MessageRef) {
        let request =
            (self.client).delete_message(Id::from(message.channel), Id::from(message.message));
        if let Err(err) = send(&self.client, request).await {
            warn!(error = %err, "cannot delete a message");
        }
    }

    pub async fn post_card(&self, channel: NonZeroU64, card: &Card) -> Option<NonZeroU64> {
        let head = self.head(card).await;
        let components = card::components(card, &head, true);
        let attachments = card::attachments(head);
        let posted = create_message(
            &self.client,
            channel,
            &[],
            Some(&components),
            Some(&attachments),
            None,
        )
        .await?;
        message_id(posted).await
    }

    // A member who blocks DMs from server members makes this fail.
    pub async fn direct_message(&self, member: NonZeroU64, card: &Card) -> Option<MessageRef> {
        let channel = async {
            let channel = send(
                &self.client,
                self.client.create_private_channel(Id::from(member)),
            )
            .await?;
            Ok::<_, Box<dyn std::error::Error + Send + Sync>>(channel.model().await?.id)
        };
        let channel = channel
            .await
            .inspect_err(|err| warn!(error = %err, "cannot open a DM"))
            .ok()?
            .into_nonzero();
        let message = self.post_card(channel, card).await?;
        Some(MessageRef { channel, message })
    }

    pub async fn edit_card(&self, message: MessageRef, card: &Card, enabled: bool) {
        let head = self.head(card).await;
        let components = card::components(card, &head, enabled);
        let attachments = card::attachments(head);
        // The new head replaces the old file, and without one the old file stays unseen.
        let mut request = self
            .client
            .update_message(Id::from(message.channel), Id::from(message.message))
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .components(Some(&components));
        if !attachments.is_empty() {
            request = request.attachments(&attachments).keep_attachment_ids(&[]);
        }
        let result = send(&self.client, request).await;
        if let Err(err) = result {
            warn!(error = %err, "cannot edit a message");
        }
    }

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
            Response::Buttons { embed, buttons } => InteractionResponse {
                kind: InteractionResponseType::ChannelMessageWithSource,
                data: Some(InteractionResponseData {
                    components: Some(vec![button_row(&buttons)]),
                    flags: Some(MessageFlags::EPHEMERAL),
                    ..embed_data(&embed)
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
            Response::Update { embed } => InteractionResponse {
                kind: InteractionResponseType::UpdateMessage,
                data: Some(InteractionResponseData {
                    components: Some(Vec::new()),
                    ..embed_data(&embed)
                }),
            },
            Response::Embed { embed, ephemeral } => InteractionResponse {
                kind: InteractionResponseType::ChannelMessageWithSource,
                data: Some(InteractionResponseData {
                    flags: ephemeral.then_some(MessageFlags::EPHEMERAL),
                    ..embed_data(&embed)
                }),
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

    pub async fn follow_up(&self, token: &str, embed: Embed) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let embeds = [discord_embed(&embed)];
        let result = send(
            &self.client,
            self.client
                .interaction(application_id)
                .create_followup(token)
                .embeds(&embeds)
                .allowed_mentions(Some(&AllowedMentions::default())),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer a slash command");
        }
    }

    // Without buttons, the reply keeps the components it has.
    pub async fn edit_response(&self, token: &str, embed: Embed, buttons: &[Button]) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let embeds = [discord_embed(&embed)];
        let row = [button_row(buttons)];
        let result = send(
            &self.client,
            self.client
                .interaction(application_id)
                .update_response(token)
                .embeds(Some(&embeds))
                .components((!buttons.is_empty()).then_some(&row[..])),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer a slash command");
        }
    }

    async fn application_id(&self) -> Option<Id<ApplicationMarker>> {
        let fetched = self
            .application_id
            .get_or_try_init(|| async {
                let response = send(&self.client, self.client.current_user_application()).await?;
                let application = response.model().await?;
                Ok::<_, Box<dyn std::error::Error + Send + Sync>>(application.id)
            })
            .await;
        match fetched {
            Ok(id) => Some(*id),
            Err(err) => {
                warn!(error = %err, "cannot read the Discord application");
                None
            }
        }
    }

    pub async fn add_reaction(&self, channel: NonZeroU64, message: NonZeroU64, emoji: &str) {
        let emoji = RequestReactionType::Unicode { name: emoji };
        let result = send(
            &self.client,
            self.client
                .create_reaction(Id::from(channel), Id::from(message), &emoji),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot add a reaction");
        }
    }

    pub async fn remove_reaction(&self, channel: NonZeroU64, message: NonZeroU64, emoji: &str) {
        let emoji = RequestReactionType::Unicode { name: emoji };
        let result = send(
            &self.client,
            self.client
                .delete_current_user_reaction(Id::from(channel), Id::from(message), &emoji),
        )
        .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot remove a reaction");
        }
    }
}

// Discord shows the timestamp in the footer, in each reader's own time zone.
fn discord_embed(embed: &Embed) -> DiscordEmbed {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| Timestamp::from_micros(since.as_micros() as i64).ok());
    DiscordEmbed {
        author: embed.author.as_ref().map(|name| EmbedAuthor {
            icon_url: embed.icon_url.clone(),
            name: name.clone(),
            proxy_icon_url: None,
            url: None,
        }),
        color: Some(embed.color),
        description: Some(embed.description.clone()).filter(|text| !text.is_empty()),
        fields: embed
            .fields
            .iter()
            .map(|(name, value)| EmbedField {
                inline: true,
                name: name.clone(),
                value: value.clone(),
            })
            .collect(),
        flags: None,
        footer: None,
        image: None,
        kind: "rich".into(),
        provider: None,
        thumbnail: None,
        timestamp: now,
        title: None,
        url: None,
        video: None,
    }
}
