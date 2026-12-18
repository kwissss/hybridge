use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tracing::{Instrument, info, warn};

use crate::api::Api;
use crate::bridge::{Action, Event, MessageRef, Relayed, Side};
use crate::discord::members::MemberFinder;
use crate::discord::panel::PanelPoster;
use crate::discord::post::Poster;
use crate::discord::role_sync::RoleJob;
use crate::minecraft::ToMinecraft;
use crate::store::StoreJob;
use crate::telemetry::{self, Instruments};

pub struct Effects {
    pub to_minecraft: mpsc::Sender<ToMinecraft>,
    pub poster: Poster,
    pub api: Api,
    pub fetched: mpsc::Sender<Event>,
    pub readiness: Arc<AtomicBool>,
    pub panel_poster: PanelPoster,
    pub member_finder: Arc<MemberFinder>,
    pub role_jobs: mpsc::Sender<RoleJob>,
    pub store_jobs: mpsc::Sender<StoreJob>,
    pub logout: mpsc::Sender<()>,
    pub instruments: Instruments,
}

impl Effects {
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
                let posted = self.poster.post(channel, &embeds, &[], None).await;
                if posted {
                    for Relayed { chat, messages } in relayed {
                        self.instruments.relayed(Side::Discord, chat, messages);
                    }
                }
            }
            Action::PostCard { channel, card } => {
                self.poster.post_card(channel, &card).await;
            }
            Action::Reply {
                channel,
                message,
                embed,
                buttons,
            } => {
                self.poster
                    .post(channel, &[embed], &buttons, Some(message))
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
            } => self.poster.add_reaction(channel, message, emoji).await,
            Action::RemoveReaction {
                channel,
                message,
                emoji,
            } => self.poster.remove_reaction(channel, message, emoji).await,
            Action::Alert { channel, embed } => {
                warn!(alert = embed.description, title = embed.author, "alert");
                if let Some(channel) = channel {
                    self.poster.post(channel, &[embed], &[], None).await;
                }
            }
            Action::PostJoinRequest {
                channel,
                player,
                card,
            } => {
                let message = self.poster.post_card(channel, &card).await;
                let message = message.map(|message| MessageRef { channel, message });
                self.answer(Event::JoinRequestPosted { player, message });
            }
            Action::PostApprovalRequest {
                request,
                channel,
                embed,
                buttons,
            } => {
                let message = self.poster.post_buttons(channel, &embed, &buttons).await;
                let message = message.map(|message| MessageRef { channel, message });
                self.answer(Event::ApprovalRequestPosted { request, message });
            }
            Action::EditPost { message, embed } => self.poster.edit_post(message, &embed).await,
            Action::PostSignUp { channel, card } => {
                let message = self.poster.post_card(channel, &card).await;
                self.answer(Event::SignUpPosted { channel, message });
            }
            Action::DirectMessage { member, card } => {
                let message = self.poster.direct_message(member, &card).await;
                self.answer(Event::DirectMessageSent { member, message });
            }
            Action::EditMessage {
                message,
                card,
                enabled,
            } => self.poster.edit_card(message, &card, enabled).await,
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
                let sent = self
                    .panel_poster
                    .direct_message(link.discord, &panel, below.as_deref())
                    .await;
                if !sent && !self.panel_poster.reply(channel, message, &panel).await {
                    self.answer(Event::DirectMessageFailed(link));
                }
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
                    self.poster.post(channel, &[embed], &[], None).await;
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

    // The core reads its answers from the queue that it works through, so waiting for room
    // would never end, and a full queue loses the answer.
    fn answer(&self, event: Event) {
        if let Err(TrySendError::Full(event)) = self.fetched.try_send(event) {
            let event = telemetry::event_name(&event);
            warn!(event, "the core's queue is full, so an answer is lost");
        }
    }

    // A full queue means a long disconnect, and a line that waited that long is stale.
    fn to_game(&self, message: ToMinecraft) {
        if let Err(TrySendError::Full(_)) = self.to_minecraft.try_send(message) {
            warn!("the queue to Minecraft is full, so a line is lost");
        }
    }
}
