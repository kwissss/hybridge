use std::num::NonZeroU64;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use twilight_http::api_error::{ApiError, GeneralApiError};
use twilight_http::error::{Error, ErrorType};
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_http::{Client, Response as Posted};
use twilight_model::channel::message::component::{
    ActionRow, Button as DiscordButton, ButtonStyle, Component,
};
use twilight_model::channel::message::embed::{EmbedAuthor, EmbedFooter};
use twilight_model::channel::message::{
    AllowedMentions, Embed as DiscordEmbed, EmojiReactionType, Message, MessageFlags,
};
use twilight_model::http::attachment::Attachment;
use twilight_model::id::Id;
use twilight_model::id::marker::ApplicationMarker;
use twilight_model::util::Timestamp;

use super::application::Application;
use super::card;
use super::first_text;
use super::http::send;
use super::retries::retried;
pub use super::webhook::Sent;
use super::webhook::{Body, Webhooks};
use crate::bridge::{
    Art, AsPlayer, Button, Card, CardHead, ChatEmbed, HeadEmoji, HeadUpload, Mark, MessageRef,
    NewestMessage, PlayerUuid, ReactionEmoji, RelayedLines,
};
use crate::heads::{Head, Heads, art};

// The PNG of each SVG in assets/emojis, by its name, which build.rs makes.
include!(concat!(env!("OUT_DIR"), "/emojis.rs"));
use crate::telemetry;

// A mark without an SVG in assets/emojis fails the build, not its upload at the start.
const _: () = {
    let mut mark = 0;
    while mark < Mark::ALL.len() {
        assert!(
            has_image(Mark::ALL[mark].name()),
            "a mark has no SVG in assets/emojis"
        );
        mark += 1;
    }
};

// The user of a very old bot can have another ID than its application. Its online notice is then
// always a post of its own.
pub fn newest_message(message: &Message, application: Id<ApplicationMarker>) -> NewestMessage {
    let own = message.author.id == application.cast();
    NewestMessage {
        message: message.id.into_nonzero(),
        text: own.then(|| first_text(&message.components)).flatten(),
    }
}

const fn has_image(name: &str) -> bool {
    let mut image = 0;
    while image < EMOJI_IMAGES.len() {
        if same(EMOJI_IMAGES[image].0.as_bytes(), name.as_bytes()) {
            return true;
        }
        image += 1;
    }
    false
}

const fn same(one: &[u8], other: &[u8]) -> bool {
    match (one, other) {
        ([], []) => true,
        ([first, one @ ..], [second, other @ ..]) => *first == *second && same(one, other),
        _ => false,
    }
}

type Failure = Box<dyn std::error::Error + Send + Sync>;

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
        .inspect_err(|err| {
            telemetry::warn_failed!(err, "cannot post to Discord");
        })
        .ok()
}

async fn message_id(posted: Posted<Message>) -> Option<NonZeroU64> {
    let message = posted.model().await;
    let message = message.inspect_err(|err| {
        telemetry::warn_failed!(err, "cannot read a post");
    });
    Some(message.ok()?.id.into_nonzero())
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
        disabled: !enabled || button.disabled,
        emoji: button
            .emoji
            .map(|name| EmojiReactionType::Unicode { name: name.into() }),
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
    pub(super) client: Arc<Client>,
    pub(super) application: Arc<Application>,
    heads: Heads,
    webhooks: Webhooks,
}

impl Poster {
    pub fn new(client: Arc<Client>, heads: Heads, application: Arc<Application>) -> Self {
        Self {
            webhooks: Webhooks::new(client.clone()),
            client,
            application,
            heads,
        }
    }

    // The future owns what it needs, so it can run on a task of its own.
    pub fn head(&self, card: &Card) -> impl Future<Output = Head> + Send + use<> {
        let heads = self.heads.clone();
        let head = match &card.head {
            Some(CardHead::Thumbnail(uuid)) => Ok(*uuid),
            Some(CardHead::Picture(url)) => Err(Head::Url(url.clone())),
            None => Err(Head::Missing),
        };
        async move {
            match head {
                Ok(uuid) => heads.of(uuid).await,
                Err(head) => head,
            }
        }
    }

    pub(super) async fn draw(
        &self,
        card: &Card,
        enabled: bool,
    ) -> (Vec<Component>, Vec<Attachment>) {
        let head = self.head(card).await;
        let components = card::components(card, &head, enabled);
        (components, card::attachments(head))
    }

    // The embed and card looks post as the bot, and a post as the player goes through the webhook.
    pub async fn post_lines(&self, channel: NonZeroU64, lines: &RelayedLines, head: Head) -> Sent {
        let posted = match lines {
            RelayedLines::Embeds(embeds) => {
                let embeds: Vec<DiscordEmbed> = embeds.iter().map(discord_embed).collect();
                match create_message(&self.client, channel, &embeds, None, None, None).await {
                    Some(posted) => message_id(posted).await,
                    None => None,
                }
            }
            RelayedLines::Card(card) => self.post_card(channel, card, head).await,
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
        let Some(application) = self.application.id().await else {
            return Sent::Failed;
        };
        (self.webhooks)
            .execute(application, channel, player, body)
            .await
    }

    pub async fn prepare_webhook(&self, channel: NonZeroU64) {
        if let Some(application) = self.application.id().await {
            self.webhooks.prepare(application, channel).await;
        }
    }

    pub async fn delete_message(&self, message: MessageRef) {
        let request =
            (self.client).delete_message(Id::from(message.channel), Id::from(message.message));
        if let Err(err) = send(&self.client, request).await {
            telemetry::warn_failed!(err, "cannot delete a message");
        }
    }

    pub async fn newest_message(&self, channel: NonZeroU64) -> Option<NewestMessage> {
        let application = self.application.id().await?;
        let read = async {
            let request = self.client.channel_messages(Id::from(channel)).limit(1);
            Ok::<_, Failure>(send(&self.client, request).await?.model().await?)
        };
        match read.await {
            Ok(messages) => messages
                .first()
                .map(|message| newest_message(message, application)),
            Err(err) => {
                telemetry::warn_failed!(err, "cannot read the newest message of a channel");
                None
            }
        }
    }

    pub async fn post_card(
        &self,
        channel: NonZeroU64,
        card: &Card,
        head: Head,
    ) -> Option<NonZeroU64> {
        self.send_card(channel, card, head, None).await
    }

    // A Discord reply to the message, which the bridge does not need to find again.
    pub async fn reply(&self, channel: NonZeroU64, message: NonZeroU64, card: &Card, head: Head) {
        self.send_card(channel, card, head, Some(message)).await;
    }

    async fn send_card(
        &self,
        channel: NonZeroU64,
        card: &Card,
        head: Head,
        reply: Option<NonZeroU64>,
    ) -> Option<NonZeroU64> {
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
    pub async fn direct_message(
        &self,
        member: NonZeroU64,
        card: &Card,
        head: Head,
    ) -> Option<MessageRef> {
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
            .inspect_err(|err| {
                telemetry::warn_failed!(err, "cannot open a DM");
            })
            .ok()?
            .into_nonzero();
        let message = self.post_card(channel, card, head).await?;
        Some(MessageRef { channel, message })
    }

    // True when Discord no longer has the message.
    pub async fn edit_card(
        &self,
        message: MessageRef,
        card: &Card,
        enabled: bool,
        head: Head,
    ) -> bool {
        let components = card::components(card, &head, enabled);
        let attachments = card::attachments(head);
        let no_pings = AllowedMentions::default();
        // The new head replaces the old file, and without one the old file stays unseen.
        let mut request = self
            .client
            .update_message(Id::from(message.channel), Id::from(message.message))
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .components(Some(&components))
            .allowed_mentions(Some(&no_pings));
        if !attachments.is_empty() {
            request = request.attachments(&attachments).keep_attachment_ids(&[]);
        }
        let result = send(&self.client, request).await;
        match result {
            Err(err) if unknown_message(&err) => true,
            Err(err) => {
                telemetry::warn_failed!(err, "cannot edit a message");
                false
            }
            Ok(_) => false,
        }
    }
    // None when Discord did not answer, so the bridge cannot tell which heads exist.
    pub async fn head_emojis(&self) -> Option<Vec<HeadEmoji>> {
        let application = self.application.id().await?;
        let listed = async {
            let request = self.client.get_application_emojis(application);
            Ok::<_, Failure>(send(&self.client, request).await?.model().await?)
        };
        let listed = listed.await;
        let listed = listed.inspect_err(|err| {
            telemetry::warn_failed!(err, "cannot list the app's emojis");
        });
        let emojis = listed.ok()?.items.into_iter();
        let emojis = emojis.map(|emoji| HeadEmoji {
            name: emoji.name,
            id: emoji.id.into_nonzero(),
        });
        Some(emojis.collect())
    }

    // The core names the emoji after the player's UUID. Discord takes a 128 by 128 image of at
    // most 256 KiB.
    pub async fn upload_head_emoji(
        &self,
        uuid: PlayerUuid,
        name: &str,
        replaces: Option<NonZeroU64>,
        current_art: Option<&Art>,
    ) -> HeadUpload {
        let Some(application) = self.application.id().await else {
            return HeadUpload::Failed;
        };
        let Some(image) = self.heads.emoji_image(uuid).await else {
            return HeadUpload::Failed;
        };
        let art = art(&image);
        if current_art == Some(&art) {
            return HeadUpload::Same;
        }
        self.delete_emoji(application, replaces).await;
        match self.upload_emoji(application, name, &image).await {
            Some(emoji) => HeadUpload::Uploaded { emoji, art },
            None => HeadUpload::Failed,
        }
    }

    pub async fn delete_app_emoji(&self, emoji: NonZeroU64) {
        if let Some(application) = self.application.id().await {
            self.delete_emoji(application, Some(emoji)).await;
        }
    }

    pub async fn upload_mark(
        &self,
        mark: Mark,
        replaces: Option<NonZeroU64>,
    ) -> Option<NonZeroU64> {
        let application = self.application.id().await?;
        self.delete_emoji(application, replaces).await;
        let (_, image) = EMOJI_IMAGES.iter().find(|(name, _)| *name == mark.name())?;
        self.upload_emoji(application, mark.name(), image).await
    }

    async fn delete_emoji(&self, application: Id<ApplicationMarker>, emoji: Option<NonZeroU64>) {
        let Some(emoji) = emoji else {
            return;
        };
        let request = self
            .client
            .delete_application_emoji(application, Id::from(emoji));
        if let Err(err) = send(&self.client, request).await {
            telemetry::warn_failed!(err, "cannot delete an emoji");
        }
    }

    async fn upload_emoji(
        &self,
        application: Id<ApplicationMarker>,
        name: &str,
        png: &[u8],
    ) -> Option<NonZeroU64> {
        let image = format!("data:image/png;base64,{}", STANDARD.encode(png));
        let uploaded = async {
            let request = (self.client).add_application_emoji(application, name, &image);
            Ok::<_, Failure>(send(&self.client, request).await?.model().await?)
        };
        let uploaded = uploaded.await;
        let uploaded = uploaded.inspect_err(|err| {
            telemetry::warn_failed!(err, "cannot upload an emoji");
        });
        Some(uploaded.ok()?.id.into_nonzero())
    }

    pub async fn add_reaction(
        &self,
        channel: NonZeroU64,
        message: NonZeroU64,
        emoji: ReactionEmoji,
    ) {
        let emoji = match emoji {
            ReactionEmoji::Unicode(name) => RequestReactionType::Unicode { name },
            ReactionEmoji::Mark(mark, id) => RequestReactionType::Custom {
                id: Id::from(id),
                name: Some(mark.name()),
            },
        };
        let result = send(
            &self.client,
            self.client
                .create_reaction(Id::from(channel), Id::from(message), &emoji),
        )
        .await;
        if let Err(err) = result {
            telemetry::warn_failed!(err, "cannot add a reaction");
        }
    }
}

// Discord's code for a message that it no longer has.
const UNKNOWN_MESSAGE: u64 = 10008;

fn unknown_message(err: &Error) -> bool {
    matches!(
        err.kind(),
        ErrorType::Response {
            error: ApiError::General(GeneralApiError {
                code: UNKNOWN_MESSAGE,
                ..
            }),
            ..
        }
    )
}

// Discord shows the timestamp in the footer, in each reader's own time zone.
fn discord_embed(embed: &ChatEmbed) -> DiscordEmbed {
    let time = (embed.time).and_then(|time| Timestamp::from_secs(time as i64).ok());
    DiscordEmbed {
        author: Some(EmbedAuthor {
            icon_url: embed.head.clone(),
            name: embed.name.clone(),
            proxy_icon_url: None,
            url: None,
        }),
        color: embed.color,
        description: Some(embed.text.clone()).filter(|text| !text.is_empty()),
        fields: Vec::new(),
        flags: None,
        footer: embed.footer.as_ref().map(|text| EmbedFooter {
            icon_url: None,
            proxy_icon_url: None,
            text: text.clone(),
        }),
        image: None,
        kind: "rich".into(),
        provider: None,
        thumbnail: None,
        timestamp: time,
        title: None,
        url: None,
        video: None,
    }
}
