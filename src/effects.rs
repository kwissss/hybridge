use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tracing::{Instrument, info, warn};

use crate::api::Api;
use crate::bridge::{
    Action, AlertKind, Card, ChatPost, Event, Fetched, HeadUpload, MemberSearch, MessageRef,
    PanelResponse, Post, Relayed, RelayedLines, Response, ServerMemberRead, Side,
};
use crate::discord::members::MemberFinder;
use crate::discord::panel::{Dm, PanelPoster};
use crate::discord::post::{Poster, Sent};
use crate::discord::role_sync::RoleJob;
use crate::heads::Head;
use crate::instruments::{Instruments, Queue};
use crate::minecraft::ToMinecraft;
use crate::store::StoreJob;
use crate::telemetry::{self, LOGIN_CODE, Linked, Traced};

mod edits;
mod queue;

use queue::{Ahead, Owed};
pub use queue::{PostJob, spawn_queue};

pub struct Effects {
    pub to_minecraft: mpsc::Sender<ToMinecraft>,
    pub poster: Arc<Poster>,
    pub posts: mpsc::Sender<PostJob>,
    // The edits of interaction messages, such as a panel or a deferred answer, in order.
    pub edits: mpsc::Sender<PostJob>,
    // The jobs in the queue of edits that wait or run.
    pub pending_edits: Arc<AtomicUsize>,
    pub api: Api,
    pub priority: Linked<Event>,
    pub readiness: Arc<AtomicBool>,
    pub panel_poster: Arc<PanelPoster>,
    pub member_finder: Arc<MemberFinder>,
    pub role_jobs: mpsc::Sender<Traced<RoleJob>>,
    pub store_jobs: mpsc::Sender<Traced<StoreJob>>,
    pub logout: mpsc::Sender<()>,
    pub instruments: Instruments,
    pub stopping: bool,
}

impl Effects {
    // Discord needs an interaction reply within 3 seconds, so the core loop never waits for
    // room in the post queue. On a stop, the stop's own posts go out ahead of the queue, each on a
    // task of its own, so a panic ends only its post and the rest of the stop goes on.
    async fn queue(&self, job: impl Future<Output = ()> + Send + 'static) {
        if self.stopping {
            let _ = tokio::spawn(job.in_current_span()).await;
            return;
        }
        if let Err(TrySendError::Full(_)) = self.posts.try_send(Box::pin(job.in_current_span())) {
            telemetry::warn_failed!("the queue of Discord posts is full", "a post is lost");
            self.instruments.dropped(Queue::Posts);
        }
    }

    async fn post<F>(&self, job: impl FnOnce(Arc<Poster>) -> F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.queue(job(self.poster.clone())).await
    }

    async fn post_card(&self, channel: NonZeroU64, card: Card) {
        let head = self.head(Some(&card));
        self.post(|poster| async move {
            poster.post_card(channel, &card, head.await).await;
        })
        .await;
    }

    fn head(&self, card: Option<&Card>) -> impl Future<Output = Head> + Send + use<> {
        let drawing = card.map(|card| Ahead::start(self.poster.head(card)));
        async move {
            match drawing {
                Some(drawing) => drawing.take().await.unwrap_or(Head::Missing),
                None => Head::Missing,
            }
        }
    }

    // The core waits for the answer, so a panic in the work answers with the failed form.
    fn reply(&self, failed: Event, work: impl Future<Output = Event> + Send + 'static) {
        let priority = self.priority.clone();
        let work = tokio::spawn(work.in_current_span());
        tokio::spawn(
            async move {
                let _ = priority.send(work.await.unwrap_or(failed));
            }
            .in_current_span(),
        );
    }

    pub async fn apply(&self, action: Action) {
        match action {
            Action::PanelRespond {
                interaction,
                response: PanelResponse::Update(panel),
            } if self.edits_pending() => {
                let panel_poster = self.panel_poster.clone();
                let edited = interaction.clone();
                self.update(interaction, async move {
                    panel_poster.edit(&edited, &panel).await
                });
            }
            Action::PanelRespond {
                interaction,
                response,
            } => {
                let panel_poster = self.panel_poster.clone();
                self.answer(
                    async move { panel_poster.respond(interaction, response).await },
                    async {},
                );
            }
            Action::EditPanel { interaction, panel } => {
                let panel_poster = self.panel_poster.clone();
                self.edit(async move { panel_poster.edit(&interaction, &panel).await });
            }
            Action::SaveSetting(change) => {
                let _ = self
                    .store_jobs
                    .send(Traced::current(StoreJob::Setting(change)))
                    .await;
            }
            Action::ForgetSettings(keys) => {
                let _ = self
                    .store_jobs
                    .send(Traced::current(StoreJob::Forget(keys)))
                    .await;
            }
            Action::RecordChange(change) => {
                let _ = self
                    .store_jobs
                    .send(Traced::current(StoreJob::History(change)))
                    .await;
            }
            Action::PostChat(ChatPost {
                channel,
                lines,
                relayed,
            }) => {
                let instruments = self.instruments.clone();
                let head = self.head(card_of(&lines));
                self.post(|poster| async move {
                    if let Sent::Posted(_) = poster.post_lines(channel, &lines, head.await).await {
                        count_relayed(&instruments, relayed);
                    }
                })
                .await;
            }
            Action::PostCard { channel, card } => self.post_card(channel, card).await,
            Action::Reply {
                channel,
                message,
                card,
            } => {
                let head = self.head(Some(&card));
                self.post(|poster| async move {
                    poster.reply(channel, message, &card, head.await).await
                })
                .await;
            }
            Action::SendInGame(text) => self.to_game(ToMinecraft::Send(Traced::current(text))),
            // The posts must not wait for the lookup. The lock of the webhooks keeps a post to the
            // same channel from making a second webhook meanwhile.
            Action::PrepareWebhook(channel) => {
                let poster = self.poster.clone();
                tokio::spawn(
                    async move { poster.prepare_webhook(channel).await }.in_current_span(),
                );
            }
            // Discord applies overlapping requests in any order, and the last set of one server
            // must win, so they go through the post queue. A lost job counts as a failed call.
            Action::SetCommands { server, shown } => {
                let owed = Owed::new(
                    self.priority.clone(),
                    Event::CommandsFailed { server, shown },
                );
                self.post(|poster| async move {
                    let done = poster.set_commands(server, shown).await;
                    owed.pay((!done).then_some(Event::CommandsFailed { server, shown }));
                })
                .await;
            }
            // A full queue holds a /logout already, so a second adds nothing.
            Action::Logout => {
                let _ = self.logout.try_send(());
            }
            Action::ReconnectMinecraft => self.to_game(ToMinecraft::Reconnect),
            // A slow API must not hold up the relay, so each fetch runs on its own.
            Action::Fetch(fetch) => {
                let api = self.api.clone();
                self.reply(
                    Event::Fetched(Fetched {
                        fetch: fetch.clone(),
                        result: Err("the fetch panicked".into()),
                    }),
                    async move { Event::Fetched(api.fetch(fetch).await) },
                );
            }
            Action::AddReaction {
                channel,
                message,
                emoji,
            } => {
                self.post(
                    |poster| async move { poster.add_reaction(channel, message, emoji).await },
                )
                .await;
            }
            Action::Alert {
                channel,
                card,
                kind,
            } => {
                let alert = card.sections.join("\n");
                // An expired login code is no problem, so it logs at INFO.
                match kind {
                    AlertKind::LoginPrompt => warn!(target: LOGIN_CODE, alert, "alert"),
                    AlertKind::LoginExpired => info!(alert, "alert"),
                    _ => warn!(alert, "alert"),
                }
                if let Some(channel) = channel {
                    self.post_card(channel, card).await;
                }
            }
            // The owner of a lost post acts as on a failed one.
            Action::Post { tag, post } => {
                let owed = Owed::new(self.priority.clone(), Event::Posted { tag, message: None });
                let instruments = self.instruments.clone();
                let head = self.head(match &post {
                    Post::Chat(chat) => card_of(&chat.lines),
                    Post::Card { card, .. } | Post::Dm { card, .. } => Some(card),
                });
                self.post(|poster| async move {
                    let head = head.await;
                    let message = match post {
                        Post::Chat(ChatPost {
                            channel,
                            lines,
                            relayed,
                        }) => match poster.post_lines(channel, &lines, head).await {
                            Sent::Posted(message) => {
                                count_relayed(&instruments, relayed);
                                Some(MessageRef { channel, message })
                            }
                            Sent::Refused => return owed.pay(Some(Event::WebhookRefused(tag))),
                            Sent::Failed => None,
                        },
                        Post::Card { channel, card } => poster
                            .post_card(channel, &card, head)
                            .await
                            .map(|message| MessageRef { channel, message }),
                        Post::Dm { member, card } => {
                            poster.direct_message(member, &card, head).await
                        }
                    };
                    owed.pay(Some(Event::Posted { tag, message }));
                })
                .await;
            }
            // A post waits for the head, so the upload does not wait behind the post queue.
            Action::UploadHeadEmoji {
                uuid,
                name,
                replaces,
                current_art,
            } => {
                let poster = self.poster.clone();
                self.reply(
                    Event::HeadEmojiUploaded {
                        uuid,
                        upload: HeadUpload::Failed,
                    },
                    async move {
                        let upload = (poster)
                            .upload_head_emoji(uuid, &name, replaces, current_art.as_deref())
                            .await;
                        Event::HeadEmojiUploaded { uuid, upload }
                    },
                );
            }
            Action::DeleteEmoji { emoji } => {
                let poster = self.poster.clone();
                tokio::spawn(async move { poster.delete_app_emoji(emoji).await }.in_current_span());
            }
            Action::UploadMark { mark, replaces } => {
                let poster = self.poster.clone();
                self.reply(Event::MarkUploaded { mark, emoji: None }, async move {
                    let emoji = poster.upload_mark(mark, replaces).await;
                    Event::MarkUploaded { mark, emoji }
                });
            }
            Action::DeleteMessage { message } => {
                self.post(|poster| async move { poster.delete_message(message).await })
                    .await;
            }
            Action::DirectMessage { member, card } => {
                let head = self.head(Some(&card));
                self.post(|poster| async move {
                    poster.direct_message(member, &card, head.await).await;
                })
                .await;
            }
            Action::EditMessage {
                message,
                card,
                enabled,
            } => {
                let head = self.head(Some(&card));
                let priority = self.priority.clone();
                self.post(|poster| async move {
                    if poster.edit_card(message, &card, enabled, head.await).await {
                        let _ = priority.send(Event::MessagesDeleted(vec![message.message]));
                    }
                })
                .await;
            }
            Action::Save(part) => {
                let _ = self
                    .store_jobs
                    .send(Traced::current(StoreJob::Save(part)))
                    .await;
            }
            Action::LinkNotice {
                link,
                panel,
                below,
                dm,
                channel,
                message,
            } => {
                let failed = Event::DirectMessageFailed {
                    link: link.clone(),
                    refused: false,
                    in_channel: false,
                };
                let owed = Owed::new(self.priority.clone(), failed);
                let panel_poster = self.panel_poster.clone();
                self.queue(async move {
                    let mut refused = false;
                    if dm {
                        let to = link.discord;
                        match panel_poster
                            .direct_message(to, &panel, below.as_deref())
                            .await
                        {
                            Dm::Sent => return owed.pay(None),
                            Dm::Refused => refused = true,
                            Dm::Failed => {}
                        }
                    }
                    let in_channel = panel_poster.reply(channel, message, &panel).await;
                    let failed = Event::DirectMessageFailed {
                        link,
                        refused,
                        in_channel,
                    };
                    owed.pay((refused || !in_channel).then_some(failed));
                })
                .await;
            }
            Action::FindMember { channel, username } => {
                let finder = self.member_finder.clone();
                self.reply(
                    Event::MemberFound {
                        username: username.clone(),
                        search: MemberSearch::Failed,
                    },
                    async move {
                        let search = finder.find(channel, &username).await;
                        Event::MemberFound { username, search }
                    },
                );
            }
            Action::ReadServerMembers { channel } => {
                let finder = self.member_finder.clone();
                self.reply(Event::ServerMembers(ServerMemberRead::Failed), async move {
                    Event::ServerMembers(finder.read_all(channel).await)
                });
            }
            Action::SyncRoles {
                channel,
                member,
                add,
                remove,
                nickname,
                roles_out_of_reach,
                in_run,
                reason,
            } => {
                let job = RoleJob::Sync {
                    channel,
                    member,
                    add,
                    remove,
                    nickname,
                    roles_out_of_reach,
                    in_run,
                    reason,
                };
                self.role_job(job);
            }
            Action::ReadMemberRoles { channel, member } => {
                self.role_job(RoleJob::ReadRoles { channel, member });
            }
            Action::ReadNicknames { channel, members } => {
                self.role_job(RoleJob::ReadNicknames { channel, members });
            }
            Action::Audit { channel, card } => {
                info!(text = card.sections.join("\n"), "audit entry");
                if let Some(channel) = channel {
                    self.post_card(channel, card).await;
                }
            }
            Action::SetAccountState(state) => self.instruments.account_state(state),
            Action::RelayedToGame(chat) => self.instruments.relayed(Side::Minecraft, chat, 1),
            Action::LogUnhandled { line, count } => {
                info!(target: "hybridge::unhandled", line, count, "unhandled line");
            }
            Action::LogCutList(lines) => {
                warn!(lines = lines.join("\n"), "member list cut short");
            }
            Action::Respond {
                interaction,
                response: Response::UpdateCard(card),
            } if self.edits_pending() => {
                let (poster, edited) = (self.poster.clone(), interaction.clone());
                self.update(interaction, async move {
                    poster.edit_response(&edited, &card).await
                });
            }
            Action::Respond {
                interaction,
                response,
            } => {
                let poster = self.poster.clone();
                self.answer(
                    async move { poster.respond(interaction, response).await },
                    async {},
                );
            }
            Action::EditResponse { interaction, card } => {
                let poster = self.poster.clone();
                self.edit(async move { poster.edit_response(&interaction, &card).await });
            }
            Action::SetReadiness(ready) => {
                self.readiness.store(ready, Ordering::Relaxed);
                info!(ready, "readiness changed");
            }
        }
    }

    // The core sends no more role jobs than the queue holds, so a full queue is a bug. The core
    // counts the lost job as done, so the queue gets its place back.
    fn role_job(&self, job: RoleJob) {
        if let Err(TrySendError::Full(_)) = self.role_jobs.try_send(Traced::current(job)) {
            telemetry::warn_failed!("the role sync queue is full", "a role job is lost");
            self.instruments.dropped(Queue::RoleSync);
            self.priority.send(Event::RoleJobDone);
        }
    }

    // A full queue means a long disconnect, and a line that waited that long is stale.
    fn to_game(&self, message: ToMinecraft) {
        if let Err(TrySendError::Full(_)) = self.to_minecraft.try_send(message) {
            telemetry::warn_failed!("the queue to Minecraft is full", "a line is lost");
            self.instruments.dropped(Queue::ToMinecraft);
        }
    }
}

// A post as the player has no head file, so only the card look draws one.
fn card_of(lines: &RelayedLines) -> Option<&Card> {
    match lines {
        RelayedLines::Card(card) => Some(card),
        _ => None,
    }
}

fn count_relayed(instruments: &Instruments, relayed: Vec<Relayed>) {
    for Relayed { chat, messages } in relayed {
        instruments.relayed(Side::Discord, chat, messages);
    }
}
