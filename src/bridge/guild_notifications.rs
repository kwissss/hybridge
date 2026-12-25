use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::chat_line::{Notification, Tone};
use super::commands::moderation::{self, Credit};
use super::directory::{Player, Unknown, Waiting};
use super::discord_text::OutsideText;
use super::grouped_notices::{GroupLine, Who};
use super::held_posts::HeadWait;
use super::invites::SentInvite;
use super::login_notices::login_text;
use super::{Action, Card, Core, GREEN, LoginNotices, PostTag, RED, notification};

// The guild notifications that wait for the UUID of their player, one lookup for each line.
#[derive(Default)]
pub(super) struct GuildNotifications {
    pub(super) finding: Waiting<Line>,
    next: u64,
}

pub(super) struct Line {
    number: u64,
    // As the line names them, empty for news about the whole guild.
    player: String,
    kind: Notification,
    text: String,
    tone: Tone,
    officer: Option<Credit>,
    // The time of the line.
    now: Instant,
    at: SystemTime,
    // The join needs no check, and the welcome went before the lookup.
    welcomed: bool,
    // The card went out before the lookup to keep its place, and waits for it as a held post.
    held: bool,
    // The login notice of the card, which keeps only the latest.
    notice: Option<PostTag>,
}

impl Line {
    fn grouped(&self, who: Who) -> GroupLine {
        GroupLine::new(self.number, who, &self.player, &self.text, self.at)
    }
}

impl Notification {
    fn is_login_notice(self) -> bool {
        matches!(self, Notification::LoggedIn | Notification::LoggedOut)
    }
}

impl Core {
    pub(super) fn guild_notification(
        &mut self,
        kind: Notification,
        text: String,
        player: Option<String>,
        tone: Tone,
        officer: Option<Credit>,
        now: Instant,
    ) -> Vec<Action> {
        let number = self.notifications.next;
        self.notifications.next += 1;
        let mut line = Line {
            number,
            player: player.clone().unwrap_or_default(),
            kind,
            text,
            tone,
            officer,
            now,
            at: self.wall_time(now),
            welcomed: false,
            held: false,
            notice: None,
        };
        let Some(player) = player else {
            let card = self.notification_card(&line, None, None);
            let Some(channel) = self.notification_channel() else {
                return vec![];
            };
            return self.post_card(channel, card);
        };
        // The bridge account is no member to welcome, to date, or to rank.
        if kind == Notification::JoinedGuild && self.bridge_account_named(&player) {
            self.account_joined(None);
            return vec![];
        }
        line.welcomed = kind == Notification::JoinedGuild && self.guild_joined(&player);
        self.slot_freed(kind, now);
        // Made before the lookup, and posted only while it waits.
        let held = self.notification_card(&line, Some(HeadWait::Notification(number)), None);
        let grouped = line.grouped(Who::Finding);
        self.notifications.finding.push(&player, line);
        let mut actions = self.find_uuid(&player, now);
        let waiting = |line: &Line| line.number == number;
        if self.notifications.finding.find_mut(waiting).is_some() {
            let (notice, posted) = self.post_notification(kind, held, grouped, now);
            actions.extend(posted);
            if let Some(line) = self.notifications.finding.find_mut(waiting) {
                line.held = true;
                line.notice = notice;
            }
        }
        actions
    }

    // Each feature keeps its own rule for a player whom the player directory found no UUID for.
    pub(super) fn notification_found(
        &mut self,
        line: Line,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        let player = found.as_ref().ok().cloned();
        let player = player.as_ref();
        let kind = line.kind;
        let invite = match player {
            Some(player) if kind == Notification::JoinedGuild => {
                self.take_invite_and_give_rank(player, now)
            }
            _ => None,
        };
        let invite = invite.and_then(|(invite, saved)| {
            actions.extend(saved);
            invite
        });
        let text = &line.text;
        let listed = found.as_ref().map_err(|unknown| unknown.missing);
        actions.extend(self.member_list_notification(
            kind,
            text,
            &line.player,
            listed,
            line.now,
            now,
        ));
        actions.extend(self.mute_notification(kind, text, player, line.now, now));
        actions.extend(self.seen_notification(kind, player, line.at));
        if let Some(player) = player {
            actions.extend(self.rank_hold_notification(kind, player.uuid));
        }
        let kick = line
            .officer
            .as_ref()
            .and_then(|officer| officer.kick.clone());
        actions.extend(self.leave_notification(kind, text, player, kick, line.at, now));
        let found = match kind {
            Notification::JoinedGuild => {
                actions.extend(self.guild_join_found(found, line.at, line.welcomed, now));
                None
            }
            _ => Some(found),
        };
        // The notice names the officer, so the bridge account's head would mislead.
        let head = player
            .filter(|player| line.officer.is_none() || !self.bridge_account.is(player.uuid))
            .map(|player| player.uuid);
        let notice = match line.held {
            true => {
                let invited = invite.as_ref().map(invited_by).into_iter().collect();
                self.held_card_found(HeadWait::Notification(line.number), head, invited);
                actions.extend(self.grouped_player_found(line.number, head, now));
                line.notice
            }
            false => {
                let card =
                    self.notification_card(&line, head.map(HeadWait::Emoji), invite.as_ref());
                let grouped = line.grouped(head.map_or(Who::Unknown, Who::Player));
                let (notice, posted) = self.post_notification(kind, card, grouped, now);
                actions.extend(posted);
                notice
            }
        };
        if let (Some(tag), Some(found)) = (notice, found) {
            actions.extend(self.login_notice_found(tag, line.now, found));
        }
        actions
    }

    // The tag of a login notice that keeps only the latest, and the post.
    fn post_notification(
        &mut self,
        kind: Notification,
        card: Card,
        grouped: GroupLine,
        now: Instant,
    ) -> (Option<PostTag>, Vec<Action>) {
        let Some(channel) = self.notification_channel() else {
            return (None, vec![]);
        };
        if !kind.is_login_notice() {
            return (None, self.post_card(channel, card));
        }
        match self.settings.login_notices() {
            LoginNotices::Off => (None, vec![]),
            LoginNotices::On => (None, self.post_card(channel, card)),
            LoginNotices::Grouped => (None, self.grouped_notice(channel, grouped, now)),
            LoginNotices::Latest => {
                let (tag, actions) = self.login_notice(channel, card, now);
                (Some(tag), actions)
            }
        }
    }

    fn notification_channel(&self) -> Option<NonZeroU64> {
        self.settings
            .notification_channel()
            .or(self.settings.guild_channel())
            .filter(|&channel| self.access().can_post(channel))
    }

    fn notification_card(
        &self,
        line: &Line,
        waits: Option<HeadWait>,
        invite: Option<&SentInvite>,
    ) -> Card {
        let text = match &line.officer {
            Some(officer) => moderation::credit(
                &line.text,
                self.bridge_account.name().map(OutsideText::plain),
                &officer.label,
            ),
            None => line.text.clone(),
        };
        let card = match line.kind {
            Notification::JoinedGuild => {
                let mut sections = vec![format!("### 👋 {}", OutsideText::from(&text))];
                sections.extend(invite.map(invited_by));
                Card::new(GREEN, None, sections, Vec::new())
            }
            kind => {
                let color = match line.tone {
                    Tone::Good => GREEN,
                    Tone::Bad => RED,
                };
                match kind.is_login_notice() {
                    true => {
                        let section = format!("-# {}", login_text(&line.player, &text));
                        Card::new(color, None, vec![section], Vec::new())
                    }
                    false => notification(&text, None, color),
                }
            }
        };
        Card { waits, ..card }
    }
}

fn invited_by(invite: &SentInvite) -> String {
    match &invite.rank {
        Some(rank) => format!("Invited by <@{}> as {rank}", invite.officer),
        None => format!("Invited by <@{}>", invite.officer),
    }
}
