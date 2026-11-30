use std::num::NonZeroU64;
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::sync::{OnceCell, mpsc};
use tracing::{error, warn};
use twilight_cache_inmemory::{DefaultInMemoryCache, ResourceType};
use twilight_gateway::{
    Event as GatewayEvent, EventTypeFlags, Intents, Shard, ShardId, StreamExt as _,
};
use twilight_http::Client;
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_model::application::interaction::modal::ModalInteractionComponent;
use twilight_model::application::interaction::{InteractionData, InteractionType};
use twilight_model::channel::Message;
use twilight_model::channel::message::component::{
    ActionRow, Button as DiscordButton, ButtonStyle, Component, Label, TextInput, TextInputStyle,
};
use twilight_model::channel::message::embed::{EmbedAuthor, EmbedField};
use twilight_model::channel::message::{
    AllowedMentions, Embed as DiscordEmbed, MessageFlags, MessageType,
};
use twilight_model::guild::PartialMember;
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, UserMarker};
use twilight_model::user::User;
use twilight_model::util::Timestamp;

use crate::bridge::{
    Attachment, Button, ButtonPress, DiscordMessage, DiscordUser, Embed, Event, Interaction,
    MentionNames, ModalSubmit, PostedEmbed, Reply, Response, Side, SlashCommand,
};
use crate::slash_commands::{read, register_commands};

pub async fn run_gateway(token: String, events: mpsc::UnboundedSender<Event>) {
    let intents = Intents::GUILDS | Intents::GUILD_MESSAGES | Intents::MESSAGE_CONTENT;
    let client = Client::new(token.clone());
    let mut shard = Shard::new(ShardId::ONE, token, intents);
    let cache = DefaultInMemoryCache::builder()
        .resource_types(ResourceType::CHANNEL | ResourceType::ROLE)
        .build();
    let wanted = EventTypeFlags::READY
        | EventTypeFlags::RESUMED
        | EventTypeFlags::MESSAGE_CREATE
        | EventTypeFlags::GUILD_CREATE
        | EventTypeFlags::GUILD_DELETE
        | EventTypeFlags::CHANNEL_CREATE
        | EventTypeFlags::CHANNEL_UPDATE
        | EventTypeFlags::CHANNEL_DELETE
        | EventTypeFlags::ROLE_CREATE
        | EventTypeFlags::ROLE_UPDATE
        | EventTypeFlags::ROLE_DELETE
        | EventTypeFlags::INTERACTION_CREATE;
    let mut own_id = None;
    let mut application_id = None;
    while let Some(item) = shard.next_event(wanted).await {
        if let Ok(event) = &item {
            cache.update(event);
        }
        let event = match item {
            Ok(GatewayEvent::Ready(ready)) => {
                own_id = Some(ready.user.id);
                application_id = Some(ready.application.id);
                Event::Connected(Side::Discord)
            }
            // Commands for one server appear at once, unlike global commands.
            Ok(GatewayEvent::GuildCreate(guild)) => {
                if let Some(application_id) = application_id {
                    register_commands(&client, application_id, guild.id()).await;
                }
                continue;
            }
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::ApplicationCommand =>
            {
                let interaction = interaction.0;
                let (Some(InteractionData::ApplicationCommand(data)), Some(user), Some(channel)) = (
                    &interaction.data,
                    interaction.author(),
                    interaction.channel.as_ref(),
                ) else {
                    continue;
                };
                let (name, arguments) = read(&data.name, &data.options);
                Event::SlashCommand(SlashCommand {
                    interaction: Interaction {
                        id: interaction.id.into_nonzero(),
                        token: interaction.token.clone(),
                    },
                    name,
                    arguments,
                    channel: channel.id.into_nonzero(),
                    user: user.id.into_nonzero(),
                    author: discord_user(user, interaction.member.as_ref(), false),
                    roles: member_roles(interaction.member.as_ref()),
                })
            }
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::MessageComponent =>
            {
                let interaction = interaction.0;
                let (Some(InteractionData::MessageComponent(data)), Some(user)) =
                    (&interaction.data, interaction.author())
                else {
                    continue;
                };
                Event::ButtonPress(ButtonPress {
                    interaction: Interaction {
                        id: interaction.id.into_nonzero(),
                        token: interaction.token.clone(),
                    },
                    button: data.custom_id.clone(),
                    user: user.id.into_nonzero(),
                    author: discord_user(user, interaction.member.as_ref(), false),
                    roles: member_roles(interaction.member.as_ref()),
                })
            }
            Ok(GatewayEvent::InteractionCreate(interaction))
                if interaction.kind == InteractionType::ModalSubmit =>
            {
                let interaction = interaction.0;
                let Some(InteractionData::ModalSubmit(data)) = &interaction.data else {
                    continue;
                };
                Event::ModalSubmit(ModalSubmit {
                    interaction: Interaction {
                        id: interaction.id.into_nonzero(),
                        token: interaction.token.clone(),
                    },
                    modal: data.custom_id.clone(),
                    value: data
                        .components
                        .iter()
                        .find_map(typed_text)
                        .unwrap_or_default(),
                })
            }
            Ok(GatewayEvent::Resumed) => Event::Connected(Side::Discord),
            Ok(GatewayEvent::GatewayClose(_)) => Event::Disconnected(Side::Discord),
            Ok(GatewayEvent::MessageCreate(message))
                if matches!(message.kind, MessageType::Regular | MessageType::Reply) =>
            {
                Event::DiscordMessage(Box::new(discord_message(message.message, &cache, own_id)))
            }
            Ok(_) => continue,
            Err(err) => {
                warn!(error = %err, "Discord gateway error");
                continue;
            }
        };
        if events.send(event).is_err() {
            return;
        }
    }
    error!("the Discord gateway closed for good, check the Discord token");
    let _ = events.send(Event::Disconnected(Side::Discord));
}

fn discord_message(
    message: Message,
    cache: &DefaultInMemoryCache,
    own_id: Option<Id<UserMarker>>,
) -> DiscordMessage {
    let users = message.mentions.iter().map(|mention| {
        let nick = mention
            .member
            .as_ref()
            .and_then(|member| member.nick.clone());
        (
            mention.id.get(),
            nick.unwrap_or_else(|| mention.name.clone()),
        )
    });
    let roles = message.mention_roles.iter().filter_map(|&id| {
        let role = cache.role(id)?;
        Some((id.get(), role.resource().name.clone()))
    });
    // A message lists no channel mentions, so every channel of the server gets a name.
    let channel_ids = message
        .guild_id
        .and_then(|guild| cache.guild_channels(guild))
        .map(|ids| ids.iter().copied().collect::<Vec<_>>())
        .unwrap_or_default();
    let channels = channel_ids.into_iter().filter_map(|id| {
        let name = cache.channel(id)?.name.clone()?;
        Some((id.get(), name))
    });
    let names = MentionNames {
        users: users.collect(),
        roles: roles.collect(),
        channels: channels.collect(),
    };
    let reply_to = message.referenced_message.map(|target| Reply {
        author: discord_user(
            &target.author,
            target.member.as_ref(),
            target.webhook_id.is_some(),
        ),
        bridge_post: (Some(target.author.id) == own_id).then(|| {
            target
                .embeds
                .iter()
                .filter_map(|embed| embed.author.as_ref())
                .map(|author| PostedEmbed {
                    author: author.name.clone(),
                    icon_url: author.icon_url.clone(),
                })
                .collect()
        }),
    });
    DiscordMessage {
        id: message.id.into_nonzero(),
        channel: message.channel_id.into_nonzero(),
        user: message.author.id.into_nonzero(),
        author: discord_user(
            &message.author,
            message.member.as_ref(),
            message.webhook_id.is_some(),
        ),
        content: message.content,
        reply_to,
        sticker: !message.sticker_items.is_empty(),
        attachments: message
            .attachments
            .into_iter()
            .map(|attachment| Attachment {
                url: attachment.url,
                content_type: attachment.content_type,
            })
            .collect(),
        names,
    }
}

// twilight's TextInput still has the deprecated label field, and a literal must set it.
#[allow(deprecated)]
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

fn typed_text(component: &ModalInteractionComponent) -> Option<String> {
    match component {
        ModalInteractionComponent::TextInput(input) => Some(input.value.clone()),
        ModalInteractionComponent::Label(label) => typed_text(&label.component),
        ModalInteractionComponent::ActionRow(row) => row.components.iter().find_map(typed_text),
        _ => None,
    }
}

fn member_roles(member: Option<&PartialMember>) -> Vec<NonZeroU64> {
    member
        .map(|member| {
            member
                .roles
                .iter()
                .map(|role| role.into_nonzero())
                .collect()
        })
        .unwrap_or_default()
}

fn button_row(buttons: &[Button]) -> Component {
    Component::ActionRow(ActionRow {
        components: buttons.iter().map(discord_button).collect(),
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

fn discord_button(button: &Button) -> Component {
    Component::Button(DiscordButton {
        custom_id: Some(button.id.clone()),
        disabled: false,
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

fn discord_user(user: &User, member: Option<&PartialMember>, webhook: bool) -> DiscordUser {
    let display_name = member
        .and_then(|member| member.nick.clone())
        .or_else(|| user.global_name.clone())
        .unwrap_or_else(|| user.name.clone());
    DiscordUser {
        display_name,
        username: user.name.clone(),
        bot: user.bot || webhook,
    }
}

pub struct Poster {
    client: Client,
    application_id: OnceCell<Id<ApplicationMarker>>,
}

impl Poster {
    pub fn new(token: String) -> Self {
        Self {
            client: Client::new(token),
            application_id: OnceCell::new(),
        }
    }

    pub async fn post_embeds(
        &self,
        channel: NonZeroU64,
        embeds: &[Embed],
        reply: Option<NonZeroU64>,
    ) {
        let embeds: Vec<DiscordEmbed> = embeds.iter().map(discord_embed).collect();
        // The default allows no pings, so "@everyone" from the game pings nobody.
        let no_pings = AllowedMentions::default();
        let mut request = self
            .client
            .create_message(Id::from(channel))
            .embeds(&embeds)
            .allowed_mentions(Some(&no_pings));
        if let Some(message) = reply {
            request = request.reply(Id::from(message));
        }
        let result = request.await;
        if let Err(err) = result {
            warn!(error = %err, "cannot post to Discord");
        }
    }

    pub async fn post_buttons(&self, channel: NonZeroU64, embed: &Embed, buttons: &[Button]) {
        let embeds = [discord_embed(embed)];
        let components = [button_row(buttons)];
        let no_pings = AllowedMentions::default();
        let result = self
            .client
            .create_message(Id::from(channel))
            .embeds(&embeds)
            .components(&components)
            .allowed_mentions(Some(&no_pings))
            .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot post to Discord");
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
        };
        let result = self
            .client
            .interaction(application_id)
            .create_response(Id::from(interaction.id), &interaction.token, &response)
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
        let result = self
            .client
            .interaction(application_id)
            .create_followup(token)
            .embeds(&embeds)
            .allowed_mentions(Some(&AllowedMentions::default()))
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
        let result = self
            .client
            .interaction(application_id)
            .update_response(token)
            .embeds(Some(&embeds))
            .components((!buttons.is_empty()).then_some(&row[..]))
            .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot answer a slash command");
        }
    }

    async fn application_id(&self) -> Option<Id<ApplicationMarker>> {
        let fetched = self
            .application_id
            .get_or_try_init(|| async {
                let response = self.client.current_user_application().await?;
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
        let result = self
            .client
            .create_reaction(Id::from(channel), Id::from(message), &emoji)
            .await;
        if let Err(err) = result {
            warn!(error = %err, "cannot add a reaction");
        }
    }

    pub async fn remove_reaction(&self, channel: NonZeroU64, message: NonZeroU64, emoji: &str) {
        let emoji = RequestReactionType::Unicode { name: emoji };
        let result = self
            .client
            .delete_current_user_reaction(Id::from(channel), Id::from(message), &emoji)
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
