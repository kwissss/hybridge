use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tracing::{Instrument, error, info, warn};

use crate::api::Api;
use crate::bridge::{
    Action, AlertKind, AlertLevel, Event, Fetched, HeadUpload, MemberSearch, NetworthFailure,
    PanelResponse, PostOutcome, Response, ServerMemberRead, Side, StopReason,
};
use crate::discord::members::MemberFinder;
use crate::discord::panel::{Dm, PanelPoster};
use crate::discord::post::Poster;
use crate::discord::role_sync::{QueuedJob, RoleJob};
use crate::instruments::{Instruments, Queue, chat_name};
use crate::minecraft::ToMinecraft;
use crate::networth::Networth;
use crate::store::StoreJob;
use crate::telemetry::{self, LOGIN_CODE, Linked, Traced, start_action_span};

mod apply;
mod edits;
mod player_log;
mod posts;
mod queue;
mod reactions;

use posts::{card_of, count_relayed};
use queue::Owed;
pub use queue::{PostJob, spawn_queue};

pub struct Effects {
    pub to_minecraft: mpsc::Sender<ToMinecraft>,
    pub poster: Arc<Poster>,
    pub posts: mpsc::Sender<PostJob>,
    // The edits of interaction messages, such as a panel or a deferred answer, in order.
    pub edits: mpsc::Sender<PostJob>,
    // The reads and the sets of the slash commands, in order.
    pub slash_commands: mpsc::Sender<PostJob>,
    // The jobs in the queue of edits that wait or run.
    pub pending_edits: Arc<AtomicUsize>,
    pub api: Api,
    pub networth: Networth,
    pub priority: Linked<Event>,
    pub readiness: Arc<AtomicBool>,
    pub panel_poster: Arc<PanelPoster>,
    pub member_finder: Arc<MemberFinder>,
    pub role_jobs: mpsc::Sender<Traced<QueuedJob>>,
    pub store_jobs: mpsc::Sender<Traced<StoreJob>>,
    pub logout: mpsc::Sender<()>,
    pub start_minecraft: mpsc::Sender<()>,
    pub stop: mpsc::Sender<StopReason>,
    pub instruments: Instruments,
    pub stopping: bool,
}

impl Effects {
    // The core waits for the answer, so a panic in the work answers with the failed form.
    fn reply(&self, failed: Event, work: impl Future<Output = Event> + Send + 'static) {
        let priority = self.priority.clone();
        start_action_span().in_scope(|| {
            let work = tokio::spawn(work.in_current_span());
            tokio::spawn(
                async move {
                    let _ = priority.send(work.await.unwrap_or(failed));
                }
                .in_current_span(),
            );
        });
    }

    async fn run(&self, action: Action) {
        // Before the action adds an edit of its own.
        let deferred = self.edits_pending();
        match action {
            Action::PanelRespond {
                interaction,
                response: PanelResponse::Update(panel),
            } if deferred => {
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
                self.answer(async move { panel_poster.respond(interaction, response).await });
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
            Action::BackUp { day, keep } => {
                let _ = self
                    .store_jobs
                    .send(Traced::current(StoreJob::BackUp { day, keep }))
                    .await;
            }
            Action::PostChat(post) => {
                let instruments = self.instruments.clone();
                self.post(|poster| {
                    let head = self.head(card_of(&post.lines));
                    async move {
                        let sent = poster.post_lines(&post, head.await).await;
                        if sent.posted() {
                            count_relayed(&instruments, post.relayed);
                        }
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
                self.post(|poster| {
                    let head = self.head(Some(&card));
                    async move { poster.reply(channel, message, &card, head.await).await }
                })
                .await;
            }
            Action::SendInGame(text) => self.to_game(ToMinecraft::Send(Traced::current(text))),
            // The posts must not wait for the lookup. The lock of the webhooks keeps a post to the
            // same channel from making a second webhook meanwhile.
            Action::PrepareWebhook(channel) => {
                let poster = self.poster.clone();
                start_action_span().in_scope(|| {
                    tokio::spawn(
                        async move { poster.prepare_webhook(channel).await }.in_current_span(),
                    );
                });
            }
            // Discord applies overlapping requests in any order, and the last set of one server
            // must win, so they go through a queue. It is their own, because Discord can hold a set
            // back for many minutes. A lost job counts as a failed call.
            Action::SetCommands { server, shown, raw } => {
                let owed = Owed::new(
                    self.priority.clone(),
                    Event::CommandsFailed { server, shown },
                );
                let poster = self.poster.clone();
                self.queue_commands(async move {
                    let done = poster.set_commands(server, shown, raw).await;
                    owed.pay((!done).then_some(Event::CommandsFailed { server, shown }));
                });
            }
            // A full queue holds a /logout already, so a second adds nothing.
            Action::Logout => {
                let _ = start_action_span().in_scope(|| self.logout.try_send(()));
            }
            // A full queue holds a start already.
            Action::StartMinecraft => {
                let _ = start_action_span().in_scope(|| self.start_minecraft.try_send(()));
            }
            Action::ReconnectMinecraft => start_action_span()
                .in_scope(|| self.to_game(ToMinecraft::Reconnect(Instant::now()))),
            // A full queue holds a stop already.
            Action::Stop(reason) => {
                let _ = start_action_span().in_scope(|| self.stop.try_send(reason));
            }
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
            Action::CalculateNetworth { player, question } => {
                let networth = self.networth.clone();
                let calculated = move |total| Event::NetworthCalculated { player, total };
                self.reply(calculated(Err(NetworthFailure::Other)), async move {
                    calculated(networth.total(*question).await)
                });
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
                // The login code keeps its own target, which the log export leaves out.
                let log = |alert: &str| match (kind, kind.level()) {
                    (AlertKind::LoginPrompt, _) => warn!(target: LOGIN_CODE, alert, "alert"),
                    (_, AlertLevel::Info) => info!(alert, "alert"),
                    (_, AlertLevel::Warn) => warn!(alert, "alert"),
                    (_, AlertLevel::Error) => error!(alert, "alert"),
                };
                self.logged_card(channel, card, log).await;
            }
            Action::Post { tag, post } => self.tagged_post(tag, post).await,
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
                            .upload_head_emoji(uuid, &name, replaces, current_art.as_ref())
                            .await;
                        Event::HeadEmojiUploaded { uuid, upload }
                    },
                );
            }
            Action::DeleteEmoji { emoji } => {
                let poster = self.poster.clone();
                start_action_span().in_scope(|| {
                    tokio::spawn(
                        async move { poster.delete_app_emoji(emoji).await }.in_current_span(),
                    );
                });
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
                self.post(|poster| {
                    let head = self.head(Some(&card));
                    async move {
                        poster.direct_message(member, &card, head.await).await;
                    }
                })
                .await;
            }
            Action::EditMessage {
                message,
                card,
                enabled,
                pings,
            } => {
                let priority = self.priority.clone();
                self.post(|poster| {
                    let head = self.head(Some(&card));
                    async move {
                        if poster
                            .edit_card(message, &card, enabled, head.await, &pings)
                            .await
                        {
                            let _ = priority.send(Event::MessagesDeleted(vec![message.message]));
                        }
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
                channel_panel,
                below,
                dm,
                channel,
                message,
            } => {
                let failed = Event::DirectMessageFailed {
                    link: link.clone(),
                    refused: false,
                    reply: PostOutcome::Failed,
                };
                let owed = Owed::new(self.priority.clone(), failed);
                let panel_poster = self.panel_poster.clone();
                self.queue(|| async move {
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
                    let reply = panel_poster
                        .reply(link.discord, channel, message, &channel_panel)
                        .await;
                    let failed = Event::DirectMessageFailed {
                        link,
                        refused,
                        reply,
                    };
                    owed.pay(Some(failed));
                })
                .await;
            }
            Action::FindMember { server, username } => {
                let finder = self.member_finder.clone();
                self.reply(
                    Event::MemberFound {
                        server,
                        username: username.clone(),
                        search: MemberSearch::Failed,
                    },
                    async move {
                        let search = finder.find(server, &username).await;
                        Event::MemberFound {
                            server,
                            username,
                            search,
                        }
                    },
                );
            }
            Action::ReadServerMembers { server } => {
                let finder = self.member_finder.clone();
                let answer = move |read| Event::ServerMembers { server, read };
                self.reply(answer(ServerMemberRead::Failed), async move {
                    answer(finder.read_all(server).await)
                });
            }
            Action::SyncRoles(sync) => {
                self.role_job(QueuedJob::Answered(RoleJob::Sync(sync)));
            }
            Action::ReadLinkedMembers { server, members } => {
                self.role_job(QueuedJob::ReadLinkedMembers { server, members });
            }
            Action::ReadNicknames { server, members } => {
                let read = RoleJob::ReadNicknames { server, members };
                self.role_job(QueuedJob::Answered(read));
            }
            Action::Audit { channel, card } => {
                self.logged_card(channel, card, |text| info!(text, "audit entry"))
                    .await;
            }
            Action::SetAccountState(state) => self.instruments.account_state(state),
            Action::RelayedToGame(chat) => self.instruments.relayed(Side::Minecraft, chat, 1),
            Action::MessageLost(lost) => {
                info!(
                    reason = lost.reason.name(),
                    chat = chat_name(lost.chat),
                    message_id = %lost.message.message,
                    "gave up on a Discord message for the game"
                );
                self.instruments.lost(lost.chat, lost.reason);
            }
            Action::AnsweredLate { message, after } => {
                info!(
                    message_id = %message.message,
                    after_ms = after.as_millis() as u64,
                    "the game showed a Discord message late"
                );
            }
            Action::ReactionSeen(seen) => reactions::seen(&self.instruments, &seen),
            Action::ReactionLineDone(done) => reactions::line_done(&self.instruments, &done),
            Action::LogUnhandled { line, count } => {
                info!(target: "hybridge::unhandled", line, count, "unhandled line");
            }
            Action::LogCutList(lines) => {
                warn!(lines = lines.join("\n"), "member list cut short");
            }
            Action::LogPlayer(log) => player_log::write(&log),
            Action::Respond {
                interaction,
                response: Response::UpdateCard(card),
            } if deferred => {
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
                self.answer(async move { poster.respond(interaction, response).await });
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

    fn queue_commands(&self, job: impl Future<Output = ()> + Send + 'static) {
        let job = Traced::current(job).run(Queue::SlashCommands);
        if let Err(TrySendError::Full(_)) = self.slash_commands.try_send(Box::pin(job)) {
            telemetry::warn_failed!("the queue of slash commands is full", "a change is lost");
            self.instruments.dropped(Queue::SlashCommands);
        }
    }

    // The core sends no more role jobs than the queue holds, so a full queue is a bug. The core
    // counts the lost job as done, so the queue gets its place back.
    fn role_job(&self, job: QueuedJob) {
        let failed = job.failed();
        if let Err(TrySendError::Full(lost)) = self.role_jobs.try_send(Traced::current(job)) {
            lost.root().in_scope(|| {
                telemetry::warn_failed!("the role sync queue is full", "a role job is lost");
                self.instruments.dropped(Queue::RoleSync);
                if let Some(failed) = failed {
                    self.priority.send(failed);
                }
                self.priority.send(Event::RoleJobDone);
            });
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
