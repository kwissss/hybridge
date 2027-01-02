use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::{Level, failure_card};
use super::head_places::in_code;
use super::log_entry::LogEntry;
use super::officer_replies::Reply;
use super::outage::{FailedTry, WRONG_ACCOUNT, bridge_problem};
use super::panel_pages::{Area, Control};
use super::panel_view::{Block, Select, Style, button};
use super::setting::Key;
use super::{
    Action, AlertKind, Card, CommandAnswer, Core, GREEN, Logout, Mark, Part, Requester, YELLOW,
};

const LOGIN: &str = "Microsoft login";
// Discord refuses an edit with an older interaction token.
const REPLY_EDITABLE: Duration = Duration::from_secs(15 * 60);

// The private replies that say how a login or a logout ended.
#[derive(Default)]
pub(super) struct LoginReplies {
    // What the last confirmed /logout is for, and its reply, which gets the login link too.
    pub(super) logout: Option<(Logout, Reply)>,
    // Those to the presses of Log in, with the time of each press.
    pub(super) pressed: Vec<(Requester, Instant)>,
}

// An item of the Recommended list: a setting that the bridge works without. Its button opens the
// page where it is set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Recommended {
    LogChannel,
    OfficerChannel,
    OfficerRoles,
    AdminRoles,
    ApiKey,
}

impl Recommended {
    const ALL: [Recommended; 5] = [
        Recommended::LogChannel,
        Recommended::OfficerChannel,
        Recommended::OfficerRoles,
        Recommended::AdminRoles,
        Recommended::ApiKey,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Recommended::LogChannel => "log_channel",
            Recommended::OfficerChannel => "officer_channel",
            Recommended::OfficerRoles => "officer_roles",
            Recommended::AdminRoles => "admin_roles",
            Recommended::ApiKey => "api_key",
        }
    }

    pub fn from_name(name: &str) -> Option<Recommended> {
        Recommended::ALL
            .into_iter()
            .find(|item| item.name() == name)
    }

    fn label(self) -> &'static str {
        match self {
            Recommended::LogChannel => "Log channel",
            Recommended::OfficerChannel => "Officer channel",
            Recommended::OfficerRoles => "Officer roles",
            Recommended::AdminRoles => "Admin roles",
            Recommended::ApiKey => "Hypixel key",
        }
    }

    // The Hypixel keys are no settings of the panel.
    fn key(self) -> Option<Key> {
        match self {
            Recommended::LogChannel => Some(Key::LogChannel),
            Recommended::OfficerChannel => Some(Key::OfficerChannel),
            Recommended::OfficerRoles => Some(Key::OfficerRoles),
            Recommended::AdminRoles => Some(Key::AdminRoles),
            Recommended::ApiKey => None,
        }
    }

    pub(super) fn area(self) -> Area {
        self.key().map_or(Area::BridgeTopic, Key::page)
    }
}

impl Core {
    // The setup checklist for the overview, or nothing once the required steps are done.
    // Whoever opens the login link picks the bridge account, and the panel is public, so only
    // an admin's press of Log in shows it, in a private reply.
    pub(super) fn setup_checklist(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let account = self.bridge_account.name();
        let guild = self.current_guild();
        let channel = self.settings.guild_channel();
        let channel_works = channel.is_some_and(|channel| self.access().can_post_known(channel))
            && self.disabled_of(Key::GuildChannel).is_empty();
        if account.is_some() && guild.is_some() && channel_works {
            return Vec::new();
        }
        let required = [account.is_some(), guild.is_some(), channel_works];
        let next = required.iter().position(|done| !done);
        let mark = |step: usize| {
            self.mark(match (required[step], next == Some(step)) {
                (true, _) => Mark::SetupDone,
                (false, true) => Mark::SetupNext,
                (false, false) => Mark::SetupToDo,
            })
        };
        let admin = level == Level::Admin;
        let done = required.iter().filter(|done| **done).count();
        let login = match account {
            Some(name) => format!("{} Logged in as **{name}**", mark(0)),
            None => format!("{} Log in with the bridge account", mark(0)),
        };
        let mut blocks = vec![Block::Text(format!(
            "### Setup · {done} of {} done\n{login}",
            required.len(),
        ))];
        if account.is_none() && admin && self.bridge_account.login_link().is_some() {
            blocks.push(Block::Buttons(vec![button(
                panel,
                Control::Login,
                "Log in",
                Style::Primary,
            )]));
        }
        let mut invite = match guild {
            Some(guild) => format!("{} In the guild **{guild}**{}", mark(1), self.rank_note()),
            None => format!(
                "{} Invite {} to your guild{}",
                mark(1),
                account.map_or("the bridge account".into(), |name| format!("**{name}**")),
                if self.bridge_account.been_in_guild() {
                    ", then press Accept on the invitation in the log channel"
                } else {
                    ""
                }
            ),
        };
        if guild.is_none() && admin {
            invite.push_str(&match account {
                Some(name) => format!("\n-# Run `/g invite {}` in the game", in_code(name.plain())),
                None => "\n-# Run `/g invite <bridge account>` in the game".into(),
            });
        }
        blocks.push(Block::Text(invite));
        blocks.push(Block::Text(match channel {
            Some(channel) => format!("{} Guild channel <#{channel}>", mark(2)),
            None if admin => format!("{} Pick the guild channel", mark(2)),
            None => format!(
                "{} Set the guild channel under {}",
                mark(2),
                self.with_page_mark(Area::ChatTopic, "Chat")
            ),
        }));
        // The Chat page's menu, so the pick changes the setting as it does there.
        if !channel_works && admin {
            blocks.push(Block::Select(Select::Channel {
                id: Control::Set(Key::GuildChannel).id(panel),
                placeholder: "Guild channel".into(),
                selected: channel,
            }));
        }
        blocks
    }

    // The recommended items with a button for each that is not handled yet, or nothing once each
    // is handled. Only admins see it, because its buttons open admin pages.
    pub(super) fn recommended(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        if level != Level::Admin {
            return Vec::new();
        }
        let open: Vec<Recommended> = Recommended::ALL
            .into_iter()
            .filter(|&item| {
                !self.recommended_done(item) && !self.recommended_pressed.contains(&item)
            })
            .collect();
        if open.is_empty() {
            return Vec::new();
        }
        let done = Recommended::ALL
            .into_iter()
            .filter(|&item| self.recommended_done(item))
            .count();
        let mut lines = vec![format!(
            "-# Recommended · {done} of {} done",
            Recommended::ALL.len()
        )];
        for item in Recommended::ALL {
            let mark = self.mark(if self.recommended_done(item) {
                Mark::SetupDone
            } else {
                Mark::SetupToDo
            });
            lines.push(format!("{mark} {}", item.label()));
        }
        let buttons = open
            .into_iter()
            .map(|item| {
                button(
                    panel,
                    Control::Recommended(item),
                    item.label(),
                    Style::Secondary,
                )
            })
            .collect();
        vec![Block::Text(lines.join("\n")), Block::Buttons(buttons)]
    }

    fn recommended_done(&self, item: Recommended) -> bool {
        match item {
            Recommended::LogChannel => self.settings.log_channel().is_some(),
            Recommended::OfficerChannel => self.settings.officer_channel().is_some(),
            Recommended::OfficerRoles => !self.settings.officer_roles().is_empty(),
            Recommended::AdminRoles => !self.settings.admin_roles().is_empty(),
            Recommended::ApiKey => self.settings.lookups(),
        }
    }

    pub(super) fn recommended_pressed(&mut self, item: Recommended) -> Vec<Action> {
        if self.recommended_pressed.contains(&item) {
            return Vec::new();
        }
        self.recommended_pressed.push(item);
        vec![Action::Save(Part::RecommendedPressed(
            self.recommended_pressed.clone(),
        ))]
    }

    // A reset or a move took these settings back to their defaults, so the buttons of their
    // items show again.
    pub(super) fn recommended_reset(&mut self, keys: &[Key]) -> Vec<Action> {
        let before = self.recommended_pressed.len();
        self.recommended_pressed
            .retain(|item| item.key().is_none_or(|key| !keys.contains(&key)));
        if self.recommended_pressed.len() == before {
            return Vec::new();
        }
        vec![Action::Save(Part::RecommendedPressed(
            self.recommended_pressed.clone(),
        ))]
    }

    // The private reply to an admin's Log in, while the bridge account waits for a login.
    pub(super) fn login_reply(&self) -> Option<Card> {
        let link = self.bridge_account.login_link()?;
        let mut text = format!(
            "Open {link} in a private browser window, and log in with the bridge account, not your own."
        );
        if let Some((_, code)) = link.split_once("otc=") {
            text.push_str(&format!("\nCode: **{code}**"));
        }
        Some(Card::titled(LOGIN, &text, YELLOW))
    }

    // Each admin who pressed Log in sees the login in their private reply.
    pub(super) fn logged_in_replies(&mut self, now: Instant) -> Vec<Action> {
        let Some(name) = self.bridge_account.name() else {
            return Vec::new();
        };
        let text = format!("{} Logged in as **{name}**", self.mark(Mark::Success));
        self.edit_login_replies(|| Card::titled(LOGIN, &text, GREEN), now)
    }

    // The code is no use now, so Log in shows again with the next one. While the bridge tries the
    // saved login again, no new one comes until an admin removes that login.
    pub(super) fn login_failed(&mut self, failed: FailedTry, now: Instant) -> Vec<Action> {
        let saved_login = matches!(
            failed,
            FailedTry::Login {
                saved_login: true,
                ..
            }
        );
        self.bridge_account.login_failed(saved_login);
        self.connections.outage.try_failed();
        let reply = match saved_login {
            true => format!("The login failed. The bridge tries again by itself. {WRONG_ACCOUNT}"),
            false => "The login failed. Press Log in again to get a new code.".into(),
        };
        let mut actions: Vec<Action> = self.failure_alert(failed).into_iter().collect();
        actions.extend(self.edit_login_replies(|| failure_card(LOGIN, &reply), now));
        actions
    }

    // Nobody used the code in time, which is no failure, so the alert is no problem.
    pub(super) fn login_expired(&mut self, now: Instant) -> Vec<Action> {
        self.bridge_account.login_failed(false);
        let notice = LogEntry::new(Mark::Warning, "Login code expired", YELLOW)
            .fact("Effect", "A new code comes next.");
        let mut actions = vec![Action::alert(AlertKind::LoginExpired, notice)];
        let text = "The code expired. Press Log in again to get a new code.";
        actions.extend(self.edit_login_replies(|| failure_card(LOGIN, text), now));
        actions
    }

    // The core keeps the replies only in memory, so after a restart nothing could edit them.
    pub(super) fn stopping_login_replies(&mut self, now: Instant) -> Vec<Action> {
        let text = "The bridge stopped, so this code no longer works. Press Log in again to get a new code.";
        self.edit_login_replies(|| failure_card(LOGIN, text), now)
    }

    fn edit_login_replies(&mut self, card: impl Fn() -> Card, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, pressed) in std::mem::take(&mut self.login_replies.pressed) {
            if now.duration_since(pressed) < REPLY_EDITABLE {
                let answer = CommandAnswer::on_discord(card()).private();
                actions.extend(self.answer(requester, answer));
            }
        }
        actions
    }

    // The card in a log channel that is new or that the bot can use again, so admins see the
    // bridge's state without the container log.
    pub(super) fn status_card(&self) -> Card {
        let problems = self.needs_attention();
        let color = if self.not_relaying().is_none() && problems.is_none() {
            GREEN
        } else {
            YELLOW
        };
        let mut card = Card::titled("Bridge status", &self.status_lines(), color);
        card.sections.extend(problems);
        card
    }

    // The bridge account's rank after its guild, once the member list names it.
    fn rank_note(&self) -> String {
        let rank = self
            .bridge_account
            .uuid()
            .and_then(|uuid| self.listed_rank(uuid));
        rank.map(|rank| format!(" ({rank})")).unwrap_or_default()
    }
}

pub(super) fn login_needed(link: &str) -> LogEntry {
    LogEntry::new(Mark::Warning, "Login needed", YELLOW)
        .fact("Link", link)
        .fact(
            "What to do",
            "Open the link in a private browser window. Log in with the bridge account, not your own.",
        )
}

pub(super) fn saved_login_refused() -> LogEntry {
    let error = "Microsoft no longer accepts the saved login, so the bridge asks for a new one when it next needs it.";
    bridge_problem(error).fact(
        "What to do",
        "To log in now, use the login link in the log channel. If there is none, run `/logout`.",
    )
}
