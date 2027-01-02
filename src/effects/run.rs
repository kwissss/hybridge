use std::sync::atomic::Ordering;
use std::time::Instant;

use tracing::{Instrument, error, info, warn};

use super::posts::{card_of, count_relayed};
use super::queue::Owed;
use super::{Effects, game_lines, key_requests, player_log, reactions};
use crate::bridge::{
    Action, AlertKind, AlertLevel, Event, HeadUpload, HypixelKey, MemberSearch, NameSearch,
    PanelResponse, PostOutcome, Response, ServerMemberRead, Side,
};
use crate::discord::link_notice::Dm;
use crate::discord::role_sync::{QueuedJob, RoleJob};
use crate::minecraft::{MenuInput, ToMinecraft};
use crate::store::StoreJob;
use crate::telemetry::{LOGIN_CODE, Traced, start_action_span};

impl Effects {
    pub(super) async fn run(&self, action: Action) {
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
            Action::KeepPlayerHistory(entry) => self.keep_player_history(entry),
            Action::ReadPlayerHistory(question) => self.read_player_history(question),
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
            Action::ClickInGameMenu { container, slot } => {
                let click = MenuInput::Click { container, slot };
                self.to_game(ToMinecraft::Menu(Traced::current(click)));
            }
            Action::CloseGameMenu(container) => {
                let close = MenuInput::Close { container };
                self.to_game(ToMinecraft::Menu(Traced::current(close)));
            }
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
            // A full queue holds a /logout of each kind already, so another adds nothing.
            Action::Logout(logout) => {
                let _ = start_action_span().in_scope(|| self.logout.try_send(logout));
            }
            // A full queue holds a start already.
            Action::StartMinecraft => {
                let _ = start_action_span().in_scope(|| self.start_minecraft.try_send(()));
            }
            Action::TryNow => start_action_span().in_scope(|| self.try_now.notify_waiters()),
            Action::ReconnectMinecraft => start_action_span()
                .in_scope(|| self.to_game(ToMinecraft::Reconnect(Instant::now()))),
            // A full queue holds a stop already.
            Action::Stop(reason) => {
                let _ = start_action_span().in_scope(|| self.stop.try_send(reason));
            }
            // A slow API must not hold up the relay, so each fetch runs on its own.
            Action::Fetch(fetch) => self.fetch(fetch, HypixelKey::Application),
            Action::FetchWithGuildKey(fetch) => self.fetch(fetch, HypixelKey::Guild),
            Action::CalculateNetworth {
                player,
                profile,
                question,
            } => self.calculate_networth(player, profile, *question),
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
                tag,
                channel,
                failed_try,
                card,
                role,
                kind,
            } => {
                // The login code keeps its own target, which the log export leaves out.
                let log = |alert: &str| match (kind, kind.level()) {
                    (AlertKind::LoginPrompt, _) => warn!(target: LOGIN_CODE, alert, "alert"),
                    (_, AlertLevel::Info) => info!(alert, "alert"),
                    (_, AlertLevel::Warn) => warn!(alert, "alert"),
                    (_, AlertLevel::Error) => error!(alert, "alert"),
                };
                self.logged_card(
                    tag,
                    channel,
                    card,
                    role,
                    failed_try.map(Event::AlertLost),
                    log,
                )
                .await;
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
            Action::UploadMayorHead(mayor) => {
                let poster = self.poster.clone();
                let lost = Event::MayorHeadUploaded { mayor, emoji: None };
                self.reply(lost, async move {
                    let emoji = poster.upload_mayor_head(mayor).await;
                    Event::MayorHeadUploaded { mayor, emoji }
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
                card,
                channel_card,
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
                let poster = self.poster.clone();
                self.queue(|| async move {
                    let mut refused = false;
                    if dm {
                        match poster.link_notice(link.discord, &card).await {
                            Dm::Sent => return owed.pay(None),
                            Dm::Refused => refused = true,
                            Dm::Failed => {}
                        }
                    }
                    let reply = poster
                        .link_notice_reply(link.discord, channel, message, &channel_card)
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
            Action::SearchMembers { server, name } => {
                let finder = self.member_finder.clone();
                let answer = {
                    let name = name.clone();
                    move |search| Event::MembersSearched {
                        server,
                        name,
                        search,
                    }
                };
                self.reply(answer.clone()(NameSearch::Failed), async move {
                    answer(finder.search(server, &name).await)
                });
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
                self.logged_card(None, channel, card, None, None, |text| {
                    info!(text, "audit entry")
                })
                .await;
            }
            Action::SetAccountState(state) => self.instruments.account_state(state),
            Action::RelayedToGame(chat) => self.instruments.relayed(Side::Minecraft, chat, 1),
            Action::MessageLost(lost) => game_lines::message_lost(&self.instruments, &lost),
            Action::AnsweredLate { message, after } => game_lines::answered_late(message, after),
            Action::LineUnanswered { kind } => game_lines::unanswered(kind),
            Action::ReactionSeen(seen) => reactions::seen(&self.instruments, &seen),
            Action::ReactionLineDone(done) => reactions::line_done(&self.instruments, &done),
            Action::LogUnhandled { line, count } => {
                info!(target: "hybridge::unhandled", line, count, "unhandled line");
            }
            Action::LogCutList(lines) => {
                warn!(lines = lines.join("\n"), "member list cut short");
            }
            Action::LogNotificationsOff => {
                warn!(
                    "could not turn on the guild join and leave notifications of the bridge account"
                );
            }
            Action::LogRefusedFetch { fetch, cause } => {
                warn!(?fetch, cause, "Hypixel refused a fetch with the Guild key");
            }
            Action::LogUnreadRelease { status } => {
                warn!(status, "GitHub gave no version for the latest release");
            }
            Action::LogUnreadPatchNotes { status, warns } => {
                const TEXT: &str = "Hypixel's forum gave no patch notes";
                if warns {
                    warn!(status, "{TEXT}");
                } else {
                    info!(status, "{TEXT}");
                }
            }
            Action::LogKeyRequest(request) => key_requests::write(request),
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
}
