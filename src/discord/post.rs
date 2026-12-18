use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::sync::OnceCell;
use tracing::warn;
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_http::{Client, Response as Posted};
use twilight_model::application::command::{CommandOptionChoice, CommandOptionChoiceValue};
use twilight_model::channel::message::component::{
    ActionRow, Button as DiscordButton, ButtonStyle, Component, Label, TextInput, TextInputStyle,
};
use twilight_model::channel::message::embed::EmbedAuthor;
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
pub use super::webhook::Sent;
use super::webhook::{Body, Webhooks};
use crate::bridge::{
    AsPlayer, Button, Card, CardHead, ChatEmbed, HeadEmoji, Interaction, MessageRef, PlayerUuid,
    RelayedLines, Response,
};
use crate::heads::{Head, Heads};

type Failure = Box<dyn std::error::Error + Send + Sync>;

// Discord's server errors and network errors often pass within seconds, so a request gets three
// more tries before it fails.
const WAITS: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
];

pub(super) async fn retried<T, F>(mut attempt: impl FnMut() -> F) -> Result<T, Error>
where
    F: Future<Output = Result<T, Error>>,
{
    let mut waits = WAITS.iter();
    loop {
        let err = match attempt().await {
            Ok(done) => return Ok(done),
            Err(err) => err,
        };
        match waits.next().filter(|_| passes(&err)) {
            Some(wait) => tokio::time::sleep(*wait).await,
            None => return Err(err),
        }
    }
}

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
    let no_pings = &AllowedMentions::default();
    let posted = retried(|| async move {
        let mut request = client
            .create_message(Id::from(channel))
            .allowed_mentions(Some(no_pings));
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
        send(client, request).await
    })
    .await;
    posted
        .inspect_err(|err| warn!(error = %err, "cannot post to Discord"))
        .ok()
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

pub(super) fn row_of(buttons: &[Button], enabled: bool) -> Component {
    Component::ActionRow(ActionRow {
        components: buttons
            .iter()
            .map(|button| discord_button(button, enabled))
            .collect(),
        id: None,
    })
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
    webhooks: Webhooks,
}

impl Poster {
    pub fn new(client: Arc<Client>, heads: Heads) -> Self {
        Self {
            webhooks: Webhooks::new(client.clone()),
            client,
            application_id: OnceCell::new(),
            heads,
        }
    }

    async fn head(&self, card: &Card) -> Head {
        match &card.head {
            Some(CardHead::Thumbnail(player)) => self.heads.of(player, card.head_uuid).await,
            Some(
                CardHead::Emoji(_)
                | CardHead::Uuid(_)
                | CardHead::Notification(_)
                | CardHead::ChatLine(_),
            )
            | None => Head::Missing,
        }
    }

    // The embed and card styles post as the bot, and the player styles through the webhook.
    pub async fn post_lines(&self, channel: NonZeroU64, lines: &RelayedLines) -> Sent {
        let posted = match lines {
            RelayedLines::Embeds(embeds) => {
                let embeds: Vec<DiscordEmbed> = embeds.iter().map(discord_embed).collect();
                match create_message(&self.client, channel, &embeds, None, None, None).await {
                    Some(posted) => message_id(posted).await,
                    None => None,
                }
            }
            RelayedLines::Card(card) => self.post_card(channel, card).await,
            RelayedLines::PlayerCard { player, card } => {
                let components = card::components(card, &Head::Missing, true);
                return self
                    .as_player(channel, player, Body::Card(&components))
                    .await;
            }
            RelayedLines::Player { player, text } => {
                return self.as_player(channel, player, Body::Text(text)).await;
            }
        };
        posted.map_or(Sent::Failed, Sent::Posted)
    }

    async fn as_player(&self, channel: NonZeroU64, player: &AsPlayer, body: Body<'_>) -> Sent {
        let Some(application) = self.application_id().await else {
            return Sent::Failed;
        };
        (self.webhooks)
            .execute(application, channel, player, body)
            .await
    }

    pub async fn delete_message(&self, message: MessageRef) {
        let request =
            (self.client).delete_message(Id::from(message.channel), Id::from(message.message));
        if let Err(err) = send(&self.client, request).await {
            warn!(error = %err, "cannot delete a message");
        }
    }

    pub async fn post_card(&self, channel: NonZeroU64, card: &Card) -> Option<NonZeroU64> {
        self.send_card(channel, card, None).await
    }

    // A Discord reply to the message, which the bridge does not need to find again.
    pub async fn reply(&self, channel: NonZeroU64, message: NonZeroU64, card: &Card) {
        self.send_card(channel, card, Some(message)).await;
    }

    async fn send_card(
        &self,
        channel: NonZeroU64,
        card: &Card,
        reply: Option<NonZeroU64>,
    ) -> Option<NonZeroU64> {
        let head = self.head(card).await;
        let components = card::components(card, &head, true);
        let attachments = card::attachments(head);
        let posted = create_message(
            &self.client,
            channel,
            &[],
            Some(&components),
            Some(&attachments),
            reply,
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

    pub async fn edit_response(&self, token: &str, card: &Card) {
        let Some(application_id) = self.application_id().await else {
            return;
        };
        let head = self.head(card).await;
        let components = card::components(card, &head, true);
        let attachments = card::attachments(head);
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

    // None when Discord did not answer, so the bridge cannot tell which heads exist.
    pub async fn head_emojis(&self) -> Option<Vec<HeadEmoji>> {
        let application = self.application_id().await?;
        let listed = async {
            let request = self.client.get_application_emojis(application);
            Ok::<_, Failure>(send(&self.client, request).await?.model().await?)
        };
        let listed = listed.await;
        let listed = listed.inspect_err(|err| warn!(error = %err, "cannot list the app's emojis"));
        let emojis = listed.ok()?.items.into_iter();
        let emojis = emojis.map(|emoji| HeadEmoji {
            name: emoji.name,
            id: emoji.id.into_nonzero(),
        });
        Some(emojis.collect())
    }

    // The emoji's name is the player's UUID, which the core checked. Discord takes a 128 by 128
    // image of at most 256 KiB.
    pub async fn upload_head_emoji(
        &self,
        uuid: PlayerUuid,
        replaces: Option<NonZeroU64>,
    ) -> Option<NonZeroU64> {
        let application = self.application_id().await?;
        if let Some(old) = replaces {
            let request = self
                .client
                .delete_application_emoji(application, Id::from(old));
            if let Err(err) = send(&self.client, request).await {
                warn!(error = %err, "cannot delete a head emoji");
            }
        }
        let image = self.heads.emoji_image(uuid).await?;
        let image = format!("data:image/png;base64,{}", STANDARD.encode(image));
        let uploaded = async {
            let request = (self.client).add_application_emoji(application, uuid.as_str(), &image);
            Ok::<_, Failure>(send(&self.client, request).await?.model().await?)
        };
        let uploaded = uploaded.await;
        let uploaded =
            uploaded.inspect_err(|err| warn!(error = %err, "cannot upload a head emoji"));
        Some(uploaded.ok()?.id.into_nonzero())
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
fn discord_embed(embed: &ChatEmbed) -> DiscordEmbed {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|since| Timestamp::from_micros(since.as_micros() as i64).ok());
    DiscordEmbed {
        author: Some(EmbedAuthor {
            icon_url: Some(embed.head.clone()),
            name: embed.name.clone(),
            proxy_icon_url: None,
            url: None,
        }),
        color: Some(embed.color),
        description: Some(embed.text.clone()).filter(|text| !text.is_empty()),
        fields: Vec::new(),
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
