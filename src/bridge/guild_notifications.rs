use std::time::{Instant, SystemTime};

use super::chat_line::{Notification, Tone};
use super::commands::moderation::{self, Credit};
use super::directory::{Player, Unknown, Waiting};
use super::discord_text::OutsideText;
use super::grouped_notices::{GroupLine, Who};
use super::head_places::{awaited_head_place, head_place};
use super::held_posts::HeadWait;
use super::invites::SentInvite;
use super::line_parser::skip_bracketed;
use super::login_notices::login_text;
use super::member_list::News;
use super::mute_texts::MuteLine;
use super::{
    Action, Card, Core, GREEN, Link, LoginNotices, NamedPlayer, PlayerLog, RED, notification,
};

// The guild notifications that wait for the UUID of their player, one lookup for each line.
#[derive(Default)]
pub(super) struct GuildNotifications {
    pub(super) finding: Waiting<Line>,
    // The news that wait until a member list shows which guild they are about.
    late: Vec<(Line, Result<Player, Unknown>)>,
    pub(super) next: u64,
}

impl GuildNotifications {
    // Hypixel shows the guild only the logins and logouts of its members.
    pub(super) fn show_as_member(&self, name: &str) -> bool {
        self.finding.has(name, |line| line.kind.is_login_notice())
    }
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
    // The news of another guild change no list, role, or record.
    news: News,
    // The links at the time of a mute, because the member can unlink during the lookup.
    links: Vec<Link>,
    // The join needs no check, and the welcome went before the lookup.
    welcomed: bool,
    // The card went out before the lookup to keep its place, and waits for it as a held post.
    held: bool,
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
        if kind.is_login_notice() {
            self.missed_logins.noticed(self.wall_time(now));
        }
        let mut line = Line {
            number,
            player: player.clone().unwrap_or_default(),
            kind,
            text,
            tone,
            officer,
            now,
            at: self.wall_time(now),
            // A login or a logout says the same about a player in any guild.
            news: match kind.is_login_notice() && self.guild_asked_about().is_none() {
                true => News::Counts,
                false => self.guild_news(),
            },
            links: match kind {
                Notification::Muted => self.links.all().to_vec(),
                _ => Vec::new(),
            },
            welcomed: false,
            held: false,
        };
        let Some(player) = player else {
            let card = self.notification_card(&line, None, None);
            let Some(channel) = self.access().guild_channel() else {
                return vec![];
            };
            return self.post_card(channel, card);
        };
        // The bridge account is no member to welcome, to date, or to rank.
        if kind == Notification::JoinedGuild && self.bridge_account_named(&player) {
            self.account_joined(None);
            return vec![];
        }
        if line.news == News::Counts {
            line.welcomed = kind == Notification::JoinedGuild && self.guild_joined(&player);
            self.slot_freed(kind, now);
        }
        // Made before the lookup, and posted only while it waits.
        let held = self.notification_card(&line, Some(HeadWait::Notification(number)), None);
        let grouped = line.grouped(Who::Finding);
        self.notifications.finding.push(&player, line);
        let mut actions = self.find_uuid(&player, now);
        let waiting = |line: &Line| line.number == number;
        if self.notifications.finding.find_mut(waiting).is_some() {
            actions.extend(self.post_notification(kind, held, grouped, now));
            if let Some(line) = self.notifications.finding.find_mut(waiting) {
                line.held = true;
            }
        }
        actions
    }

    // Each feature keeps its own rule for a player whom the player directory found no UUID for.
    pub(super) fn notification_found(
        &mut self,
        mut line: Line,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        line.news = self.guild_news_now(line.news);
        let player = found.as_ref().ok().cloned();
        let player = player.as_ref();
        let kind = line.kind;
        let log = match player {
            Some(player) => Some(player.into()),
            None => NamedPlayer::unknown(&line.player),
        }
        .and_then(|player| PlayerLog::of_notification(kind, player));
        let (invite, mut actions) = match line.news {
            News::Counts => self.notification_recorded(&line, found.clone(), now),
            News::Waits(_) | News::Never => (None, vec![]),
        };
        // Such a line shows the player in the game, also when it is about another guild.
        if (kind.is_login_notice() || kind == Notification::JoinedGuild)
            && let Some(player) = player
        {
            actions.extend(self.end_first_listed(player.uuid));
        }
        // The notice names the officer, so the bridge account's head would mislead.
        let head = player
            .filter(|player| line.officer.is_none() || !self.bridge_account.is(player.uuid))
            .map(|player| player.uuid);
        match line.held {
            true => {
                let invited = invite.as_ref().map(invited_by).into_iter().collect();
                self.held_card_found(HeadWait::Notification(line.number), head, invited);
                actions.extend(self.grouped_player_found(line.number, head, now));
            }
            false => {
                let card =
                    self.notification_card(&line, head.map(HeadWait::Emoji), invite.as_ref());
                let grouped = line.grouped(head.map_or(Who::Unknown, Who::Player));
                actions.extend(self.post_notification(kind, card, grouped, now));
            }
        }
        actions.extend(log.map(Action::LogPlayer));
        if let News::Waits(_) = line.news {
            self.notifications.late.push((line, found));
        }
        actions
    }

    // The news that waited, oldest first, once the bridge knows which guild they are about.
    pub(super) fn late_news_counted(&mut self, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for (line, found) in std::mem::take(&mut self.notifications.late) {
            match self.guild_news_now(line.news) {
                News::Counts => {
                    self.slot_freed(line.kind, now);
                    actions.extend(self.notification_recorded(&line, found, now).1);
                }
                News::Waits(_) => self.notifications.late.push((line, found)),
                News::Never => {}
            }
        }
        actions
    }

    // What the line changes in the member list, the roles, and the records, and the invite that a
    // player who joined took.
    fn notification_recorded(
        &mut self,
        line: &Line,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> (Option<SentInvite>, Vec<Action>) {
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
        actions.extend(self.mute_notification(kind, text, player, &line.links, line.now, now));
        actions.extend(self.seen_notification(kind, player, line.at));
        if let Some(player) = player {
            actions.extend(self.rank_moved(kind, player.uuid, now));
        }
        let kick = line
            .officer
            .as_ref()
            .and_then(|officer| officer.kick.clone());
        actions.extend(self.leave_notification(kind, text, player, kick, line.at, now));
        if kind == Notification::JoinedGuild {
            let uuid = player.map(|player| player.uuid);
            actions.extend(self.guild_join_found(found, line.at, line.welcomed, now));
            if let Some(uuid) = uuid {
                actions.extend(self.read_joined_profile(uuid, line.at, line.number, now));
            }
        }
        (invite, actions)
    }

    fn post_notification(
        &mut self,
        kind: Notification,
        card: Card,
        grouped: GroupLine,
        now: Instant,
    ) -> Vec<Action> {
        let Some(channel) = self.access().guild_channel() else {
            return vec![];
        };
        if !kind.is_login_notice() {
            return self.post_card(channel, card);
        }
        match self.settings.login_notices() {
            LoginNotices::Off => vec![],
            LoginNotices::On => self.post_card(channel, card),
            LoginNotices::Grouped => self.grouped_notice(channel, grouped, now),
        }
    }

    fn notification_card(
        &self,
        line: &Line,
        waits: Option<HeadWait>,
        invite: Option<&SentInvite>,
    ) -> Card {
        let color = match line.tone {
            Tone::Good => GREEN,
            Tone::Bad => RED,
        };
        if let Some(text) = self.mute_text(line, waits.as_ref()) {
            return Card {
                // The head has its place in the text, so nothing goes to the start of the card.
                waits: waits.filter(|waits| matches!(waits, HeadWait::Notification(_))),
                ..Card::new(color, None, vec![text], Vec::new())
            };
        }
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
            kind => match kind.is_login_notice() {
                true => {
                    let section = format!("-# {}", login_text(&line.player, &text));
                    Card::new(color, None, vec![section], Vec::new())
                }
                false => notification(&text, None, color),
            },
        };
        Card { waits, ..card }
    }

    // None for a line that is no mute, or that the bridge cannot take apart.
    fn mute_text(&self, line: &Line, waits: Option<&HeadWait>) -> Option<String> {
        let mute = MuteLine::read(line.kind, &line.text)?;
        let name = skip_bracketed(mute.by);
        let by = match &line.officer {
            Some(officer) => {
                let account = self.bridge_account.name()?;
                if account.plain() != name {
                    return None;
                }
                OutsideText::from(&officer.label).to_string()
            }
            None => {
                let head = head_place(self.uuid_of(name));
                format!("{head}{}", OutsideText::from(mute.by))
            }
        };
        let head = match waits {
            Some(HeadWait::Notification(_)) => awaited_head_place(),
            Some(&HeadWait::Emoji(uuid)) => head_place(Some(uuid)),
            _ => String::new(),
        };
        let player = OutsideText::from(mute.player);
        let length = (mute.length).map_or_else(String::new, |length| format!(" for {length}"));
        Some(format!("{by} {} {head}**{player}**{length}", mute.verb))
    }
}

fn invited_by(invite: &SentInvite) -> String {
    match &invite.rank {
        Some(rank) => format!("Invited by <@{}> as {rank}", invite.officer),
        None => format!("Invited by <@{}>", invite.officer),
    }
}
