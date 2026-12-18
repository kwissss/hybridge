use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::task::JoinHandle;
use tracing::{Instrument, info, warn};

use crate::api::Api;
use crate::bridge::{Action, Event, MessageRef, Post, Relayed, Side};
use crate::discord::members::MemberFinder;
use crate::discord::panel::PanelPoster;
use crate::discord::post::Poster;
use crate::discord::role_sync::RoleJob;
use crate::minecraft::ToMinecraft;
use crate::store::StoreJob;
use crate::telemetry::{self, Instruments};

pub type PostJob = Pin<Box<dyn Future<Output = ()> + Send>>;

// Discord needs an interaction reply within 3 seconds, so the replies go out from the core
// loop, and the posts, which can wait for a rate limit, go out in their own task in order.
// The task ends once the sender is gone and the queue is empty, so a stop can wait for it.
// The task sends its answers to the core without waiting, so the core can wait for room here.
pub fn spawn_posts() -> (mpsc::Sender<PostJob>, JoinHandle<()>) {
    let (jobs, mut queue) = mpsc::channel::<PostJob>(256);
    let worker = tokio::spawn(async move {
        while let Some(job) = queue.recv().await {
            job.await;
        }
    });
    (jobs, worker)
}

pub struct Effects {
    pub to_minecraft: mpsc::Sender<ToMinecraft>,
    pub poster: Arc<Poster>,
    pub posts: mpsc::Sender<PostJob>,
    pub api: Api,
    pub fetched: mpsc::Sender<Event>,
    pub readiness: Arc<AtomicBool>,
    pub panel_poster: Arc<PanelPoster>,
    pub member_finder: Arc<MemberFinder>,
    pub role_jobs: mpsc::Sender<RoleJob>,
    pub store_jobs: mpsc::Sender<StoreJob>,
    pub logout: mpsc::Sender<()>,
    pub instruments: Instruments,
}

impl Effects {
    async fn post(&self, job: impl Future<Output = ()> + Send + 'static) {
        let _ = self.posts.send(Box::pin(job.in_current_span())).await;
    }

    pub async fn apply(&self, action: Action) {
        match action {
            Action::PanelRespond {
                interaction,
                response,
            } => self.panel_poster.respond(interaction, response).await,
            Action::EditPanel { token, panel } => self.panel_poster.edit(&token, &panel).await,
            Action::SaveSetting(change) => {
                let _ = self.store_jobs.send(StoreJob::Setting(change)).await;
            }
            Action::PostEmbeds {
                channel,
                embeds,
                relayed,
            } => {
                let (poster, instruments) = (self.poster.clone(), self.instruments.clone());
                self.post(async move {
                    if poster.post(channel, &embeds, &[], None).await {
                        for Relayed { chat, messages } in relayed {
                            instruments.relayed(Side::Discord, chat, messages);
                        }
                    }
                })
                .await;
            }
            Action::PostCard { channel, card } => {
                let poster = self.poster.clone();
                self.post(async move {
                    poster.post_card(channel, &card).await;
                })
                .await;
            }
            Action::Reply {
                channel,
                message,
                embed,
                buttons,
            } => {
                let poster = self.poster.clone();
                self.post(async move {
                    poster
                        .post(channel, &[embed], &buttons, Some(message))
                        .await;
                })
                .await;
            }
            Action::SendInGame(text) => self.to_game(ToMinecraft::Send(text)),
            // A full queue holds a /logout already, so a second adds nothing.
            Action::Logout => {
                let _ = self.logout.try_send(());
            }
            Action::ReconnectMinecraft => self.to_game(ToMinecraft::Reconnect),
            // A slow API must not hold up the relay, so each fetch runs on its own.
            Action::Fetch(fetch) => {
                let (api, fetched) = (self.api.clone(), self.fetched.clone());
                tokio::spawn(
                    async move {
                        let _ = fetched.send(Event::Fetched(api.fetch(fetch).await)).await;
                    }
                    .in_current_span(),
                );
            }
            Action::AddReaction {
                channel,
                message,
                emoji,
            } => {
                let poster = self.poster.clone();
                self.post(async move { poster.add_reaction(channel, message, emoji).await })
                    .await;
            }
            Action::RemoveReaction {
                channel,
                message,
                emoji,
            } => {
                let poster = self.poster.clone();
                self.post(async move { poster.remove_reaction(channel, message, emoji).await })
                    .await;
            }
            Action::Alert { channel, embed } => {
                warn!(alert = embed.description, title = embed.author, "alert");
                if let Some(channel) = channel {
                    let poster = self.poster.clone();
                    self.post(async move {
                        poster.post(channel, &[embed], &[], None).await;
                    })
                    .await;
                }
            }
            Action::Post { tag, post } => {
                let (poster, fetched) = (self.poster.clone(), self.fetched.clone());
                self.post(async move {
                    let message = match post {
                        Post::Card { channel, card } => poster
                            .post_card(channel, &card)
                            .await
                            .map(|message| MessageRef { channel, message }),
                        Post::Embed {
                            channel,
                            embed,
                            buttons,
                        } => poster
                            .post_buttons(channel, &embed, &buttons)
                            .await
                            .map(|message| MessageRef { channel, message }),
                        Post::Dm { member, card } => poster.direct_message(member, &card).await,
                    };
                    answer(&fetched, Event::Posted { tag, message });
                })
                .await;
            }
            Action::EditPost { message, embed } => {
                let poster = self.poster.clone();
                self.post(async move { poster.edit_post(message, &embed).await })
                    .await;
            }
            Action::DirectMessage { member, card } => {
                let poster = self.poster.clone();
                self.post(async move {
                    poster.direct_message(member, &card).await;
                })
                .await;
            }
            Action::EditMessage {
                message,
                card,
                enabled,
            } => {
                let poster = self.poster.clone();
                self.post(async move { poster.edit_card(message, &card, enabled).await })
                    .await;
            }
            Action::FollowUp { token, embed } => self.poster.follow_up(&token, embed).await,
            Action::Save(part) => {
                let _ = self.store_jobs.send(StoreJob::Save(part)).await;
            }
            Action::LinkNotice {
                link,
                panel,
                below,
                channel,
                message,
            } => {
                let (panel_poster, fetched) = (self.panel_poster.clone(), self.fetched.clone());
                self.post(async move {
                    let sent = panel_poster
                        .direct_message(link.discord, &panel, below.as_deref())
                        .await;
                    if !sent && !panel_poster.reply(channel, message, &panel).await {
                        answer(&fetched, Event::DirectMessageFailed(link));
                    }
                })
                .await;
            }
            Action::FindMember { channel, username } => {
                let (finder, events) = (self.member_finder.clone(), self.fetched.clone());
                tokio::spawn(
                    async move {
                        let search = finder.find(channel, &username).await;
                        let _ = events.send(Event::MemberFound { username, search }).await;
                    }
                    .in_current_span(),
                );
            }
            Action::SyncRoles {
                channel,
                member,
                add,
                remove,
                nickname,
            } => {
                let job = RoleJob {
                    channel,
                    member,
                    add,
                    remove,
                    nickname,
                };
                let _ = self.role_jobs.send(job).await;
            }
            Action::Audit { channel, embed } => {
                info!(
                    text = embed.description,
                    fields = ?embed.fields,
                    title = embed.author,
                    "audit entry"
                );
                if let Some(channel) = channel {
                    let poster = self.poster.clone();
                    self.post(async move {
                        poster.post(channel, &[embed], &[], None).await;
                    })
                    .await;
                }
            }
            Action::SetAccountState(state) => self.instruments.account_state(state),
            Action::RelayedToGame(chat) => self.instruments.relayed(Side::Minecraft, chat, 1),
            Action::LogUnhandled { line, count } => {
                info!(target: "hybridge::unhandled", line, count, "unhandled line");
            }
            Action::Respond {
                interaction,
                response,
            } => self.poster.respond(interaction, response).await,
            Action::EditResponse { token, embed } => {
                self.poster.edit_response(&token, embed, &[]).await
            }
            Action::EditButtons {
                token,
                embed,
                buttons,
            } => self.poster.edit_response(&token, embed, &buttons).await,
            Action::SetReadiness(ready) => {
                self.readiness.store(ready, Ordering::Relaxed);
                info!(ready, "readiness changed");
            }
        }
    }

    // A full queue means a long disconnect, and a line that waited that long is stale.
    fn to_game(&self, message: ToMinecraft) {
        if let Err(TrySendError::Full(_)) = self.to_minecraft.try_send(message) {
            warn!("the queue to Minecraft is full, so a line is lost");
        }
    }
}

// The core reads its answers from the queue that it works through, so waiting for room
// would never end, and a full queue loses the answer.
fn answer(events: &mpsc::Sender<Event>, event: Event) {
    if let Err(TrySendError::Full(event)) = events.try_send(event) {
        let event = telemetry::event_name(&event);
        warn!(event, "the core's queue is full, so an answer is lost");
    }
}
