use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::{Level, failure_card};
use super::panel_pages::Control;
use super::panel_view::{Block, Select, Style, button};
use super::setting::Key;
use super::{Action, AlertKind, Card, CommandAnswer, Core, GREEN, SetupMark, YELLOW};

const LOGIN: &str = "Microsoft login";
// Discord refuses an edit with an older interaction token.
const REPLY_EDITABLE: Duration = Duration::from_secs(15 * 60);

impl Core {
    // The setup checklist for the overview, or nothing once the required steps are done.
    // Whoever opens the login link picks the bridge account, and the panel is public, so only
    // an admin's press of Log in shows it, in a private reply.
    pub(super) fn setup_checklist(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let account = self.bridge_account.name();
        let guild = self.current_guild();
        let channel = self.settings.guild_channel();
        if account.is_some() && guild.is_some() && channel.is_some() {
            return Vec::new();
        }
        let required = [account.is_some(), guild.is_some(), channel.is_some()];
        let next = required.iter().position(|done| !done);
        let mark = |step: usize| {
            self.setup_mark(match (required[step], next == Some(step)) {
                (true, _) => SetupMark::Done,
                (false, true) => SetupMark::Next,
                (false, false) => SetupMark::ToDo,
            })
        };
        let admin = level == Level::Admin;
        let mut steps = vec![match account {
            Some(name) => format!("{} Logged in as **{name}**", mark(0)),
            None => format!("{} Log in the bridge account", mark(0)),
        }];
        steps.push(match guild {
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
        });
        if let (None, Some(name), true) = (guild, account, admin) {
            steps.push(format!("-# Run `/g invite {}` in game", name.plain()));
        }
        steps.push(match channel {
            Some(channel) => format!("{} Guild channel <#{channel}>", mark(2)),
            None if admin => format!("{} Pick the guild channel", mark(2)),
            None => format!("{} Set the guild channel under 🗨️ Chat", mark(2)),
        });
        let done = required.iter().filter(|done| **done).count();
        let mut blocks = vec![Block::Text(format!(
            "### Setup · {done} of {} done\n{}",
            required.len(),
            steps.join("\n")
        ))];
        if account.is_none() && admin && self.bridge_account.login_link().is_some() {
            blocks.push(Block::Buttons(vec![button(
                panel,
                Control::Login,
                "Log in",
                Style::Secondary,
            )]));
        }
        // The Chat page's menu, so the pick changes the setting as it does there.
        if channel.is_none() && admin {
            blocks.push(Block::Select(Select::Channel {
                id: Control::Set(Key::GuildChannel).id(panel),
                placeholder: "Guild channel".into(),
                selected: None,
            }));
        }
        let mut optional = vec!["-# Optional".to_string()];
        for (done, label) in [
            (self.settings.log_channel().is_some(), "Log channel"),
            (!self.settings.officer_roles().is_empty(), "Officer roles"),
            (!self.settings.admin_roles().is_empty(), "Admin roles"),
            (self.settings.lookups(), "Hypixel API key"),
        ] {
            let mark = self.setup_mark(if done {
                SetupMark::Done
            } else {
                SetupMark::ToDo
            });
            optional.push(format!("{mark} {label}"));
        }
        blocks.push(Block::Text(optional.join("\n")));
        blocks
    }

    // The private reply to an admin's Log in, while the bridge account waits for a login.
    pub(super) fn login_reply(&self) -> Option<Card> {
        let link = self.bridge_account.login_link()?;
        let mut text = format!("Open {link} and log in with the bridge account.");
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
        let text = format!("✅ Logged in as **{name}**");
        self.edit_login_replies(|| Card::titled(LOGIN, &text, GREEN), now)
    }

    // The code is no use now, so Log in shows again with the next one.
    pub(super) fn login_failed(&mut self, now: Instant) -> Vec<Action> {
        self.bridge_account.login_failed();
        let text = "The login failed. Press Log in again to get a new code.";
        self.edit_login_replies(|| failure_card(LOGIN, text), now)
    }

    // Nobody used the code in time, which is no failure, so the alert is no problem.
    pub(super) fn login_expired(&mut self, now: Instant) -> Vec<Action> {
        self.bridge_account.login_failed();
        let notice = Card::titled(
            LOGIN,
            "The login code expired. A new code comes next.",
            YELLOW,
        );
        let mut actions = vec![Action::alert(AlertKind::LoginExpired, notice)];
        let text = "The code expired. Press Log in again to get a new code.";
        actions.extend(self.edit_login_replies(|| failure_card(LOGIN, text), now));
        actions
    }

    // The core keeps the replies only in memory, so after a restart nothing could edit them.
    pub(super) fn stopping_login_replies(&mut self, now: Instant) -> Vec<Action> {
        let text = "The bridge restarted, so this code no longer works. Press Log in again to get a new code.";
        self.edit_login_replies(|| failure_card(LOGIN, text), now)
    }

    fn edit_login_replies(&mut self, card: impl Fn() -> Card, now: Instant) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, pressed) in std::mem::take(&mut self.login_replies) {
            if now.duration_since(pressed) < REPLY_EDITABLE {
                let answer = CommandAnswer::on_discord(card()).private();
                actions.extend(self.answer(requester, answer, now));
            }
        }
        actions
    }

    // The card in a new log channel, so admins see the bridge's state without the container log.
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
