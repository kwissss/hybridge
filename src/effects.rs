use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::task::JoinHandle;
use tracing::{Instrument, info, warn};

use crate::api::Api;
use crate::bridge::{
    Action, AlertKind, ChatPost, Event, Fetched, HeadUpload, Interaction, MemberSearch, MessageRef,
    PanelResponse, Post, Relayed, Response, ServerMemberRead, Side,
};
use crate::discord::members::MemberFinder;
use crate::discord::panel::PanelPoster;
use crate::discord::post::{Poster, Sent};
use crate::discord::role_sync::RoleJob;
use crate::instruments::Instruments;
use crate::minecraft::ToMinecraft;
use crate::store::StoreJob;
use crate::telemetry::{self, LOGIN_CODE, Linked, Traced};

pub type PostJob = Pin<Box<dyn Future<Output = ()> + Send>>;

// The task runs its jobs in order. It ends once the sender is gone and the queue is empty, so
// a stop can wait for it.
pub fn spawn_queue() -> (mpsc::Sender<PostJob>, JoinHandle<()>) {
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
    // room in the post queue. On a stop, the stop's own posts go out ahead of the queue.
    async fn queue(&self, job: impl Future<Output = ()> + Send + 'static) -> bool {
        if self.stopping {
            job.in_current_span().await;
            return true;
        }
        match self.posts.try_send(Box::pin(job.in_current_span())) {
            Err(TrySendError::Full(_)) => {
                telemetry::warn_failed!("the queue of Discord posts is full", "a post is lost");
                false
            }
            _ => true,
        }
    }

    async fn post<F>(&self, job: impl FnOnce(Arc<Poster>) -> F) -> bool
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.queue(job(self.poster.clone())).await
    }

    // An interaction's first answer goes out at once on its own task, because Discord drops it
    // after 3 seconds, and a slow one must not hold up the core loop. Each later edit with the
    // interaction's token waits in the queue of edits behind the first answer.
    fn answer(
        &self,
        first: impl Future<Output = ()> + Send + 'static,
        then: impl Future<Output = ()> + Send + 'static,
    ) {
        let answered = tokio::spawn(first.in_current_span());
        self.edit(async move {
            let _ = answered.await;
            then.await;
        });
    }

    fn update(&self, interaction: Interaction, edit: impl Future<Output = ()> + Send + 'static) {
        let poster = self.poster.clone();
        // Discord shows no loading state for a deferred update, so the message keeps its old
        // content until the edit.
        self.answer(
            async move { poster.respond(interaction, Response::Unchanged).await },
            edit,
        );
    }

    // Discord applies overlapping requests in any order. So an answer that replaces a message
    // carries the new content only while no edit waits or runs, and later edits wait behind it in
    // the queue of edits. Otherwise it is a deferred update and its content waits in the queue of
    // edits, so the edits of one message keep their order. Only the core loop adds edits, so none
    // comes in between the check and the answer.
    fn edits_pending(&self) -> bool {
        self.pending_edits.load(Ordering::Acquire) > 0
    }

    fn edit(&self, job: impl Future<Output = ()> + Send + 'static) {
        self.pending_edits.fetch_add(1, Ordering::Relaxed);
        // A lost or dropped job drops its guard too.
        let pending = PendingEdit(self.pending_edits.clone());
        let job = async move {
            job.await;
            drop(pending);
        };
        if let Err(TrySendError::Full(_)) = self.edits.try_send(Box::pin(job.in_current_span())) {
            telemetry::warn_failed!("the queue of interaction edits is full", "an edit is lost");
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
                self.post(|poster| async move {
                    if let Sent::Posted(_) = poster.post_lines(channel, &lines).await {
                        count_relayed(&instruments, relayed);
                    }
                })
                .await;
            }
            Action::PostCard { channel, card } => {
                self.post(|poster| async move {
                    poster.post_card(channel, &card).await;
                })
                .await;
            }
            Action::Reply {
                channel,
                message,
                card,
            } => {
                self.post(|poster| async move { poster.reply(channel, message, &card).await })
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
            Action::RemoveReaction {
                channel,
                message,
                emoji,
            } => {
                self.post(
                    |poster| async move { poster.remove_reaction(channel, message, emoji).await },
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
                    self.post(|poster| async move {
                        poster.post_card(channel, &card).await;
                    })
                    .await;
                }
            }
            Action::Post { tag, post } => {
                let priority = self.priority.clone();
                let instruments = self.instruments.clone();
                let queued = self
                    .post(|poster| async move {
                        let message = match post {
                            Post::Chat(ChatPost {
                                channel,
                                lines,
                                relayed,
                            }) => match poster.post_lines(channel, &lines).await {
                                Sent::Posted(message) => {
                                    count_relayed(&instruments, relayed);
                                    Some(MessageRef { channel, message })
                                }
                                Sent::Refused => {
                                    let _ = priority.send(Event::WebhookRefused(tag));
                                    return;
                                }
                                Sent::Failed => None,
                            },
                            Post::Card { channel, card } => poster
                                .post_card(channel, &card)
                                .await
                                .map(|message| MessageRef { channel, message }),
                            Post::Dm { member, card } => poster.direct_message(member, &card).await,
                        };
                        let _ = priority.send(Event::Posted { tag, message });
                    })
                    .await;
                // The owner of a lost post acts as on a failed one.
                if !queued {
                    let _ = self.priority.send(Event::Posted { tag, message: None });
                }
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
                self.post(|poster| async move {
                    poster.direct_message(member, &card).await;
                })
                .await;
            }
            Action::EditMessage {
                message,
                card,
                enabled,
            } => {
                self.post(|poster| async move { poster.edit_card(message, &card, enabled).await })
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
                channel,
                message,
            } => {
                let (panel_poster, priority) = (self.panel_poster.clone(), self.priority.clone());
                let failed = link.clone();
                let queued = self
                    .queue(async move {
                        let sent = panel_poster
                            .direct_message(link.discord, &panel, below.as_deref())
                            .await;
                        if !sent && !panel_poster.reply(channel, message, &panel).await {
                            let _ = priority.send(Event::DirectMessageFailed(link));
                        }
                    })
                    .await;
                if !queued {
                    let _ = self.priority.send(Event::DirectMessageFailed(failed));
                }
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
                in_run,
            } => {
                let job = RoleJob::Sync {
                    channel,
                    member,
                    add,
                    remove,
                    nickname,
                    in_run,
                };
                let _ = self.role_jobs.send(Traced::current(job)).await;
            }
            Action::ReadMemberRoles { channel, member } => {
                let job = RoleJob::ReadRoles { channel, member };
                let _ = self.role_jobs.send(Traced::current(job)).await;
            }
            Action::ReadNicknames { channel, members } => {
                let job = RoleJob::ReadNicknames { channel, members };
                let _ = self.role_jobs.send(Traced::current(job)).await;
            }
            Action::Audit { channel, card } => {
                info!(text = card.sections.join("\n"), "audit entry");
                if let Some(channel) = channel {
                    self.post(|poster| async move {
                        poster.post_card(channel, &card).await;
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

    // A full queue means a long disconnect, and a line that waited that long is stale.
    fn to_game(&self, message: ToMinecraft) {
        if let Err(TrySendError::Full(_)) = self.to_minecraft.try_send(message) {
            telemetry::warn_failed!("the queue to Minecraft is full", "a line is lost");
        }
    }
}

struct PendingEdit(Arc<AtomicUsize>);

impl Drop for PendingEdit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}

fn count_relayed(instruments: &Instruments, relayed: Vec<Relayed>) {
    for Relayed { chat, messages } in relayed {
        instruments.relayed(Side::Discord, chat, messages);
    }
}
