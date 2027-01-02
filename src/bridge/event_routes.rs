use std::time::Instant;

use super::cards::YELLOW;
use super::chat_line::{ChatLine, ClassifiedLine};
use super::chat_posts::WebhookRefusal;
use super::connection::OFFLINE;
use super::line_kinds::line_kind;
use super::officer_answers::answer_card;
use super::outage::{FailedTry, bridge_problem};
use super::panel::CONFIG;
use super::setup::{login_needed, saved_login_refused};
use super::unhandled::watchdog_broadcast;
use super::{
    Action, AlertKind, ChatText, Core, Event, Mark, MessageRef, PostOutcome, Rejection, Response,
    stops,
};

impl Core {
    pub(super) fn apply(&mut self, event: Event, now: Instant) -> Vec<Action> {
        if self.answers_for_old_server(&event) {
            return self.old_server_answered(event);
        }
        match event {
            Event::ChatLine(ChatText {
                text,
                colors,
                sender,
            }) => {
                self.raw_lines.came(&text);
                let line = ClassifiedLine::new(&text, &colors, sender);
                self.trace.received = Some(line_kind(line.as_ref()));
                let Some(line) = line else {
                    return vec![];
                };
                // A line that is no answer goes before `in_flight_line`, or a waiting command takes it.
                if self.motd.login_line(&line) || watchdog_broadcast(&line) {
                    return vec![];
                }
                self.trace.player = self.player_of_line(&line);
                if let Some(ChatLine::Rejected(rejection)) = line.chat
                    && rejection.for_speed()
                {
                    return self.refused_for_speed(rejection, line, now);
                }
                if line.chat == Some(ChatLine::Rejected(Rejection::Repeat))
                    && let Some(actions) = self.in_flight_repeated(now)
                {
                    return actions;
                }
                if let Some(actions) = self.in_flight_line(&line, now) {
                    return actions;
                }
                if line.chat.is_none() {
                    return self.unhandled.came(line, now).into_iter().collect();
                }
                let mut actions = Vec::new();
                if matches!(line.chat, Some(ChatLine::Rejected(_)))
                    && !self.send_queue.chat_line_in_flight()
                {
                    actions.extend(self.unhandled.came(line.clone(), now));
                }
                actions.extend(self.chat_line(line, None, now));
                actions
            }
            Event::SlashCommand(command) if command.name == CONFIG => {
                self.config_command(command, now)
            }
            Event::SlashCommand(command) => self
                .refuse_other_server(command.server, &command.interaction)
                .unwrap_or_else(|| self.slash_command(command, now)),
            Event::Autocomplete(request) => {
                if request
                    .server
                    .is_some_and(|server| self.is_other_server(server))
                {
                    return vec![Action::Respond {
                        interaction: request.interaction,
                        response: Response::Suggestions(Vec::new()),
                    }];
                }
                self.suggest(request)
            }
            Event::Connected(side) => self.set_connection(side, true, now),
            Event::Disconnected(side) => self.set_connection(side, false, now),
            Event::BridgeAccount { name, uuid } => {
                self.bridge_account.logged_in(name, uuid);
                self.notifications_of(uuid);
                let mut actions = self.end_first_listed(uuid);
                actions.extend(self.logged_in_replies(now));
                actions.extend(self.saved_login_stays());
                actions
            }
            Event::Tick => vec![],
            Event::KeepAlive => {
                self.connections.keepalive(now);
                vec![]
            }
            Event::InLimbo(in_limbo) => {
                self.in_limbo(in_limbo, now);
                self.message_privacy_moved(in_limbo, now)
            }
            Event::TabHeader(header) => {
                self.tab_header(&header);
                vec![]
            }
            Event::GameMenuOpened(menu) => self.game_menu_opened(&menu, now),
            Event::GameMenuClosed => {
                self.message_privacy.menu_closed();
                vec![]
            }
            Event::GameMenuNotOpen => self.game_menu_not_open(now),
            Event::Press(press) => self.pressed(press, now),
            Event::BotAccess { server, access } => self.bot_access(server, access, now),
            Event::RemovedFromServer(server) => self.removed_from_server(server),
            Event::Servers(servers) => self.servers_listed(&servers),
            Event::MembersIntent(intent) => {
                self.discord_access.joins_unseen = !intent;
                vec![]
            }
            Event::JoinedServer {
                server,
                member,
                username,
                bot,
            } => self.joined_server(server, member, &username, bot),
            Event::Fetched(fetched) => self.fetched(fetched, now),
            Event::CheckKey => self.check_keys(now),
            Event::WaitStarted => {
                self.connections.wait_started();
                vec![]
            }
            Event::TryStarted => {
                self.connections.try_started();
                vec![]
            }
            Event::ConnectFailed(error) => self.connect_failed(error),
            Event::Closed(reason) => self.closed(reason),
            Event::Problem(problem) => {
                vec![Action::alert(AlertKind::Problem, bridge_problem(&problem))]
            }
            Event::SavedLoginRefused => {
                vec![Action::alert(AlertKind::Problem, saved_login_refused())]
            }
            Event::LoginFailed {
                problem,
                saved_login,
            } => {
                let failed = FailedTry::Login {
                    problem,
                    saved_login,
                };
                self.login_failed(failed, now)
            }
            Event::TokenUnread(problem) => self.login_failed(FailedTry::TokenUnread(problem), now),
            Event::LoginExpired => self.login_expired(now),
            Event::LoginPrompt(link) => {
                let mut actions = vec![Action::alert(AlertKind::LoginPrompt, login_needed(&link))];
                self.bridge_account.prompted(link.clone());
                if let Some((_, reply)) = self.login_replies.logout.take() {
                    // The admin who ran /logout gets the link in the reply.
                    self.bridge_account.prompt_counted = true;
                    let text = format!(
                        "Open {link} in a private browser window, and log in with the bridge account, not your own."
                    );
                    actions.extend(self.answer_officer(reply, answer_card(text, YELLOW)));
                }
                actions
            }
            Event::ShuttingDown(reason) => {
                let notice_replies = self.stopping_notice_replies();
                // The posts wait for Discord, which can take the rest of the stop's time.
                let mut actions = vec![self.stop_downtime(now)];
                actions.extend(notice_replies.saves);
                actions.push(stops::stopping(reason));
                actions.extend(self.close_all_panels());
                actions.extend(self.stopping_login_replies(now));
                actions.extend(self.message_privacy_stopping(now));
                actions.extend(self.in_flight_stopped(now));
                actions.extend(self.post_grace_notice());
                actions.extend(self.raw_lines_stopped());
                self.drop_reaction_waits();
                let error = self.mark_reaction(Mark::Error);
                actions.extend(self.send_queue.drop_all(error, now));
                actions.extend(self.after_lines(now));
                if self.connections.ready() {
                    actions.extend(self.notice(OFFLINE));
                }
                actions.extend(notice_replies.deletes);
                actions
            }
            Event::DiscordMessage(message) => {
                self.end_groups_before(MessageRef {
                    channel: message.channel,
                    message: message.id,
                });
                self.discord_message(*message, now)
            }
            Event::Reacted(reaction) => self.reacted(*reaction, now).into_iter().collect(),
            Event::OtherMessage(message) => {
                self.end_groups_before(message);
                vec![]
            }
            Event::MemberFound {
                username, search, ..
            } => {
                let mut actions = self.join_search_answered(&username, &search);
                actions.extend(self.member_found(&username, search, now));
                actions
            }
            Event::MembersSearched { name, search, .. } => self.members_searched(name, search, now),
            Event::DirectMessageFailed {
                link,
                refused,
                reply,
            } => self.link_notice_failed(link, refused, reply, now),
            Event::MemberSynced {
                member,
                in_run,
                outcome,
                ..
            } => self.role_sync_answered(member, in_run, &outcome),
            Event::RoleJobDone => {
                self.role_queue.job_done();
                vec![]
            }
            Event::Nicknames { read, .. } => {
                self.nicknames_read(read);
                vec![]
            }
            Event::ServerMembers { read, .. } => self.server_members_read(read, now),
            Event::Posted { tag, message } => {
                let outcome = message.map_or(PostOutcome::Failed, PostOutcome::Message);
                self.posted(tag, outcome, now)
            }
            Event::PostedWithoutId(tag) => self.posted(tag, PostOutcome::WithoutId, now),
            Event::AlertLost(failed) => {
                self.connections.outage.alert_lost(&failed);
                vec![]
            }
            Event::CommandsFailed { server, shown } => {
                self.commands_failed(server, shown);
                vec![]
            }
            Event::WebhookRefused(tag) => self.post_refused(tag, WebhookRefusal::NoPermission, now),
            Event::WebhooksFull(tag) => self.post_refused(tag, WebhookRefusal::ChannelFull, now),
            Event::MessagesDeleted(messages) => self.messages_deleted(&messages, now),
            Event::Written(result) => self.written(result),
            Event::BackedUp(result) => self.backed_up(result, now),
            Event::PlayerHistory(news) => self.player_history_news(news),
            Event::PlayerHistoryRead { question, earlier } => {
                self.player_history_read(question, earlier, now)
            }
            Event::HeadEmojis(emojis) => {
                let mut actions = self.head_emojis_listed(emojis.as_deref());
                actions.extend(self.marks_listed(emojis.as_deref()));
                actions.extend(self.mayor_heads_listed(emojis.as_deref()));
                actions
            }
            Event::HeadEmojiUploaded { uuid, upload } => {
                let mut actions = self.head_emoji_uploaded(uuid, upload, now);
                actions.extend(self.fill_blank_marks(uuid, now));
                actions.extend(self.fill_grouped_heads(uuid, now));
                actions
            }
            Event::NetworthCalculated {
                player,
                profile,
                total,
            } => self.networth_calculated(player, &profile, total, now),
            Event::MarkUploaded { mark, emoji } => self.mark_uploaded(mark, emoji),
            Event::MayorHeadUploaded { mayor, emoji } => self.mayor_head_uploaded(mayor, emoji),
        }
    }
}
