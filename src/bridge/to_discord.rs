use std::time::Instant;

use super::cards::escaped;
use super::chat_line::Notification;
use super::commands::{Level, works_in_game};
use super::{
    Action, Caller, Card, Chat, ChatLine, Core, GREEN, LoginNotices, NO_RANK_COLOR, ONLINE_LINE,
    RED, Rejection, RelayLine, Requester, YELLOW, alert, chat_line, commands::moderation,
    commands::moderation::Credit, notification,
};

impl Core {
    pub(super) fn chat_line(
        &mut self,
        line: String,
        colors: &[(usize, u32)],
        officer: Option<Credit>,
        now: Instant,
    ) -> Vec<Action> {
        match chat_line::parse(&line) {
            Some(ChatLine::Message { name, .. }) if self.bridge_account.is(&name) => {
                let relayed = self.send_queue.delivered().map(Action::RelayedToGame);
                let mut actions: Vec<Action> = relayed.into_iter().collect();
                actions.extend(self.bridge_account.spoke(now));
                actions
            }
            // Hypixel answers a send at once, so a rejection belongs to the last send.
            Some(ChatLine::Rejected(rejection)) => {
                let rejected = self.send_queue.rejected(rejection == Rejection::Repeat);
                let mut actions = rejected.reactions;
                actions.extend(self.bridge_account.rejected(
                    rejection,
                    rejected.online_line,
                    &line,
                    now,
                ));
                // The bridge reads and writes guild chat, so it turns guild chat on again, and
                // the online line after it shows whether it can speak.
                if rejection == Rejection::GuildChatOff {
                    for text in ["g toggle", ONLINE_LINE] {
                        self.send_queue.push(text);
                    }
                    actions.push(Action::alert(alert(
                        "Guild chat was turned off for the bridge account, so Hybridge turned it on again.".into(),
                        YELLOW,
                    )));
                }
                actions
            }
            Some(ChatLine::JoinRequest { player }) => self.join_requested(&player, now),
            Some(ChatLine::Invitation { inviter, guild }) => self.invited(&inviter, &guild),
            Some(ChatLine::GuildNotification {
                kind,
                text,
                player,
                good,
            }) => {
                // The member list follows guild notifications, also without notification notices.
                let mut actions = Vec::new();
                let taken = (player.as_deref())
                    .filter(|_| kind == Notification::JoinedGuild)
                    .and_then(|player| self.take_invite_and_give_rank(player, now));
                let invite = taken.map(|(invite, saved)| {
                    actions.push(saved);
                    invite
                });
                if let Some(player) = player.as_deref() {
                    actions.extend(self.roster_notification(kind, &text, player, now));
                    actions.extend(self.mute_notification(kind, &text, player, now));
                    actions.extend(self.seen_notification(kind, player, now));
                    let kick = officer.as_ref().and_then(|officer| officer.kick.clone());
                    actions.extend(self.leave_notification(kind, &text, player, kick, now));
                    actions.extend(self.guild_joined(kind, player, now));
                    self.slot_freed(kind, now);
                }
                let Some(channel) = self
                    .settings
                    .notification_channel()
                    .or(self.settings.guild_channel())
                else {
                    return actions;
                };
                if let Some(player) = player.as_deref()
                    && matches!(kind, Notification::LoggedIn | Notification::LoggedOut)
                {
                    let card = notification(&text, Some(player), if good { GREEN } else { RED });
                    actions.extend(match self.settings.login_notices() {
                        LoginNotices::Off => vec![],
                        LoginNotices::On => self.post_now(channel, card),
                        LoginNotices::Latest => self.login_notice(channel, card, player, now),
                    });
                    return actions;
                }
                let (text, player) = match officer {
                    Some(officer) => {
                        let text =
                            moderation::credit(&text, self.bridge_account.name(), &officer.label);
                        // The notice names the officer, so the bridge account's head would mislead.
                        let player = player.filter(|player| !self.bridge_account.is(player));
                        (text, player)
                    }
                    None => (text, player),
                };
                if kind == Notification::JoinedGuild {
                    let mut sections = vec![format!("### 👋 {}", escaped(&text))];
                    sections.extend(invite.map(|invite| match invite.rank {
                        Some(rank) => format!("Invited by <@{}> as {rank}", invite.officer),
                        None => format!("Invited by <@{}>", invite.officer),
                    }));
                    let card = Card::new(GREEN, player.as_deref(), sections, Vec::new());
                    let post = Action::PostCard { channel, card };
                    actions.extend(self.post_after_batches(channel, post));
                    return actions;
                }
                actions.extend(self.post_now(
                    channel,
                    notification(&text, player.as_deref(), if good { GREEN } else { RED }),
                ));
                actions
            }
            Some(ChatLine::List(list_line)) => {
                self.collect_online(list_line);
                vec![]
            }
            Some(ChatLine::Message {
                chat,
                rank,
                name,
                message,
            }) => {
                let seen = self.seen_in_chat(&name, now);
                let command = self.prefix_command(&message, works_in_game);
                let mut actions = self.relay_line(chat, rank, &name, message, colors, now);
                // A muted account cannot answer, and Discord must not show a reply the game never saw.
                if let Some((definition, arguments)) = command
                    && self.bridge_account.can_speak()
                {
                    actions.extend(self.run_command(
                        definition,
                        arguments,
                        Caller::Game(name),
                        Requester::Game(chat),
                        Level::Everyone,
                        now,
                    ));
                }
                actions.extend(seen);
                actions
            }
            None => vec![],
        }
    }

    pub(super) fn relay_line(
        &mut self,
        chat: Chat,
        rank: Option<(String, usize)>,
        name: &str,
        message: String,
        colors: &[(usize, u32)],
        now: Instant,
    ) -> Vec<Action> {
        let Some(channel) = self.bridge_channel(chat) else {
            return vec![];
        };
        let color = rank
            .and_then(|(_, offset)| {
                colors
                    .iter()
                    .rev()
                    .find(|&&(start, _)| start <= offset)
                    .map(|&(_, color)| color)
            })
            .unwrap_or(NO_RANK_COLOR);
        let line = RelayLine {
            name: name.into(),
            color,
            text: message,
        };
        self.add_to_batch(channel, line, Some(chat), now)
    }
}
