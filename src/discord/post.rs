use std::num::NonZeroU64;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use twilight_http::request::channel::reaction::RequestReactionType;
use twilight_model::channel::message::component::{
    ActionRow, Button as DiscordButton, ButtonStyle, Component,
};
use twilight_model::channel::message::{AllowedMentions, EmojiReactionType, MessageFlags};
use twilight_model::http::attachment::Attachment;
use twilight_model::id::Id;
use twilight_model::id::marker::{ApplicationMarker, ChannelMarker, MessageMarker};

use super::application::Application;
use super::card;
use super::http::{CurrentClient, Error, read_answer, send};
use super::retries::retried;
pub use super::webhook::Sent;
use super::webhook::{Body, Webhooks};
use crate::bridge::{
    Art, AsPlayer, Button, ButtonKind, Card, CardHead, ChatPost, HeadEmoji, HeadUpload, Mark,
    Mayor, MessageRef, PlayerUuid, PostOutcome, ReactionEmoji, RelayedLines,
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

// Discord pings nobody else, so "@everyone" from the game pings nobody. Only an alert has a role.
pub(super) fn allowed_mentions(pings: &[NonZeroU64], role: Option<NonZeroU64>) -> AllowedMentions {
    AllowedMentions {
        roles: role.into_iter().map(Id::from).collect(),
        users: pings.iter().copied().map(Id::from).collect(),
        ..AllowedMentions::default()
    }
}

// What came of a post in this channel. `failed` is the warning about one that Discord did not take.
pub(super) fn outcome(
    channel: NonZeroU64,
    posted: Result<Id<MessageMarker>, Error>,
    failed: &'static str,
) -> PostOutcome {
    match posted {
        Ok(message) => PostOutcome::Message(MessageRef {
            channel,
            message: message.into_nonzero(),
        }),
        Err(err @ Error::Answer(_)) => {
            telemetry::warn_failed!(err, "cannot read a post");
            PostOutcome::WithoutId
        }
        Err(err) => {
            telemetry::warn_failed!(err, "{failed}");
            PostOutcome::Failed
        }
    }
}

// The card's head can come as a file.
pub async fn create_message(
    client: &CurrentClient,
    channel: NonZeroU64,
    components: &[Component],
    attachments: &[Attachment],
    reply: Option<NonZeroU64>,
    mentions: &AllowedMentions,
) -> PostOutcome {
    let posted = retried(|| async move {
        let mut request = client
            .create_message(Id::from(channel))
            .allowed_mentions(Some(mentions))
            // twilight checks the components against the flags set before them.
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .attachments(attachments)
            .components(components);
        if let Some(message) = reply {
            request = request.reply(Id::from(message));
        }
        Ok(read_answer(client, request).await?.id)
    })
    .await;
    outcome(channel, posted, "cannot post to Discord")
}

// Discord gives the same channel again, so another try shows the member nothing.
pub(super) async fn open_dm(
    client: &CurrentClient,
    member: NonZeroU64,
) -> Result<Id<ChannelMarker>, Error> {
    let open = || read_answer(client, client.create_private_channel(Id::from(member)));
    Ok(retried(open).await?.id)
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
    let link = button.kind == ButtonKind::Link;
    Component::Button(DiscordButton {
        custom_id: (!link).then(|| button.id.clone()),
        // A link asks nothing of the bridge, so it stays on after the last edit of a card.
        disabled: !(enabled || link) || button.disabled,
        emoji: button
            .emoji
            .map(|name| EmojiReactionType::Unicode { name: name.into() }),
        id: None,
        label: Some(button.label.into()),
        sku_id: None,
        style: match button.kind {
            ButtonKind::Grey => ButtonStyle::Secondary,
            ButtonKind::Green => ButtonStyle::Success,
            ButtonKind::Red => ButtonStyle::Danger,
            ButtonKind::Link => ButtonStyle::Link,
        },
        url: link.then(|| button.id.clone()),
    })
}

pub struct Poster {
    pub(super) client: Arc<CurrentClient>,
    pub(super) application: Arc<Application>,
    heads: Heads,
    webhooks: Webhooks,
}

impl Poster {
    pub fn new(
        client: Arc<CurrentClient>,
        heads: Heads,
        application: Arc<Application>,
        test_webhook: Option<NonZeroU64>,
    ) -> Self {
        Self {
            webhooks: Webhooks::new(client.clone(), test_webhook),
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

    // The card look posts as the bot, and a post as the player goes through the webhook.
    pub async fn post_lines(&self, post: &ChatPost, head: Head) -> Sent {
        let outcome = match &post.lines {
            RelayedLines::Card(card) => {
                let mentions = allowed_mentions(&post.pings, None);
                self.send_card(post.channel, card, head, None, &mentions)
                    .await
            }
            RelayedLines::PlayerCard { player, card } => {
                let components = card::components(card, &Head::Missing, true);
                return self.as_player(post, player, Body::Card(&components)).await;
            }
            RelayedLines::Player { player, text } => {
                return self.as_player(post, player, Body::Text(text)).await;
            }
        };
        Sent::Outcome(outcome)
    }

    async fn as_player(&self, post: &ChatPost, player: &AsPlayer, body: Body<'_>) -> Sent {
        let Some(application) = self.application.id().await else {
            return Sent::Outcome(PostOutcome::Failed);
        };
        (self.webhooks)
            .execute(application, post.channel, player, body, &post.pings)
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

    pub async fn post_card(&self, channel: NonZeroU64, card: &Card, head: Head) -> PostOutcome {
        let mentions = AllowedMentions::default();
        self.send_card(channel, card, head, None, &mentions).await
    }

    pub async fn post_alert(
        &self,
        channel: NonZeroU64,
        card: &Card,
        head: Head,
        role: Option<NonZeroU64>,
    ) -> PostOutcome {
        let mentions = allowed_mentions(&[], role);
        self.send_card(channel, card, head, None, &mentions).await
    }

    // A Discord reply to the message, which the bridge does not need to find again.
    pub async fn reply(&self, channel: NonZeroU64, message: NonZeroU64, card: &Card, head: Head) {
        let mentions = AllowedMentions::default();
        self.send_card(channel, card, head, Some(message), &mentions)
            .await;
    }

    async fn send_card(
        &self,
        channel: NonZeroU64,
        card: &Card,
        head: Head,
        reply: Option<NonZeroU64>,
        mentions: &AllowedMentions,
    ) -> PostOutcome {
        let components = card::components(card, &head, true);
        let attachments = card::attachments(head);
        create_message(
            &self.client,
            channel,
            &components,
            &attachments,
            reply,
            mentions,
        )
        .await
    }

    // A member who blocks DMs from server members makes this fail.
    pub async fn direct_message(&self, member: NonZeroU64, card: &Card, head: Head) -> PostOutcome {
        match open_dm(&self.client, member).await {
            Ok(channel) => self.post_card(channel.into_nonzero(), card, head).await,
            // No message went out, also when only the answer about the channel cannot be read.
            Err(err) => {
                telemetry::warn_failed!(err, "cannot open a DM");
                PostOutcome::Failed
            }
        }
    }

    // True when Discord no longer has the message.
    pub async fn edit_card(
        &self,
        message: MessageRef,
        card: &Card,
        enabled: bool,
        head: Head,
        pings: &[NonZeroU64],
    ) -> bool {
        let components = card::components(card, &head, enabled);
        let attachments = card::attachments(head);
        let mentions = allowed_mentions(pings, None);
        // The new head replaces the old file, and without one the old file stays unseen.
        let mut request = self
            .client
            .update_message(Id::from(message.channel), Id::from(message.message))
            .flags(MessageFlags::IS_COMPONENTS_V2)
            .components(Some(&components))
            .allowed_mentions(Some(&mentions));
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
            Ok(()) => false,
        }
    }
    // None when Discord did not answer, so the bridge cannot tell which heads exist.
    pub async fn head_emojis(&self) -> Option<Vec<HeadEmoji>> {
        let application = self.application.id().await?;
        let request = self.client.get_application_emojis(application);
        let listed = read_answer(&self.client, request).await;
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

    pub async fn upload_mayor_head(&self, mayor: Mayor) -> Option<NonZeroU64> {
        let application = self.application.id().await?;
        let image = self.heads.mayor_image(mayor).await?;
        self.upload_emoji(application, &mayor.emoji_name(), &image)
            .await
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
        let request = (self.client).add_application_emoji(application, name, &image);
        let uploaded = read_answer(&self.client, request).await;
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
        let result = send(
            &self.client,
            self.client.create_reaction(
                Id::from(channel),
                Id::from(message),
                &request_emoji(emoji),
            ),
        )
        .await;
        if let Err(err) = result {
            telemetry::warn_failed!(err, "cannot add a reaction");
        }
    }

    pub async fn remove_reaction(
        &self,
        channel: NonZeroU64,
        message: NonZeroU64,
        emoji: ReactionEmoji,
    ) {
        let result = send(
            &self.client,
            self.client.delete_current_user_reaction(
                Id::from(channel),
                Id::from(message),
                &request_emoji(emoji),
            ),
        )
        .await;
        if let Err(err) = result {
            telemetry::warn_failed!(err, "cannot remove a reaction");
        }
    }
}

fn request_emoji(emoji: ReactionEmoji) -> RequestReactionType<'static> {
    match emoji {
        ReactionEmoji::Unicode(name) => RequestReactionType::Unicode { name },
        ReactionEmoji::Mark(mark, id) => RequestReactionType::Custom {
            id: Id::from(id),
            name: Some(mark.name()),
        },
    }
}

// Discord's code for a message that it no longer has.
const UNKNOWN_MESSAGE: u64 = 10008;

fn unknown_message(err: &Error) -> bool {
    err.code() == Some(UNKNOWN_MESSAGE)
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;
    use std::time::Duration;

    use twilight_http::Client;
    use twilight_http::request::TryIntoRequest;
    use twilight_model::id::Id;

    use super::outcome;
    use crate::bridge::{MessageRef, PostOutcome};
    use crate::discord::http::Error;

    // Only twilight can make the errors of a refusal, a timeout, and an answer that breaks off, so
    // those cases have no test.
    #[tokio::test]
    async fn only_a_post_whose_answer_cannot_be_read_is_up_without_an_id() {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let channel = NonZeroU64::new(42).unwrap();
        let named = PostOutcome::Message(MessageRef {
            channel,
            message: NonZeroU64::new(5).unwrap(),
        });
        let endless = std::future::pending::<()>();
        let endless = tokio::time::timeout(Duration::ZERO, endless).await;
        // twilight refuses a text over Discord's limit, so that request never goes out.
        let client = Client::new("token".into());
        let long = "x".repeat(2001);
        let request = client.create_message(Id::from(channel)).content(&long);
        let refused = request.try_into_request().map(|_| Id::new(5));
        for (name, posted, expected) in [
            ("a whole answer", Ok(Id::new(5)), named),
            (
                "an answer that never ends",
                Err(Error::from(endless.expect_err("it never ends"))),
                PostOutcome::WithoutId,
            ),
            (
                "a request that twilight refuses",
                refused.map_err(Error::from),
                PostOutcome::Failed,
            ),
            (
                "no request",
                Err(Error::from("no request")),
                PostOutcome::Failed,
            ),
        ] {
            assert_eq!(outcome(channel, posted, "a test"), expected, "{name}");
        }
    }
}
