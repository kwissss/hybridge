use std::num::NonZeroU64;

use super::cards::escaped;
use super::commands::Level;
use super::panel_pages::Control;
use super::panel_view::{Block, Style, button};
use super::{Card, Core, GREEN, YELLOW};

impl Core {
    // The setup checklist for the overview, or nothing once the required steps are done.
    // Whoever opens the login link picks the bridge account, and the panel is public, so only
    // an admin's press of Log in shows it, in a private reply.
    pub(super) fn setup_checklist(&self, panel: NonZeroU64, level: Level) -> Vec<Block> {
        let account = self.bridge_account.name();
        let guild = self.bridge_account.current_guild();
        let channel = self.settings.guild_channel();
        if account.is_some() && guild.is_some() && channel.is_some() {
            return Vec::new();
        }
        let mut blocks = Vec::new();
        let mut lines = vec!["**Setup**".to_string()];
        let log_in = "❌ Log in the bridge account";
        match account {
            Some(name) => lines.push(format!("✅ Logged in as **{}**", escaped(name))),
            None if level == Level::Admin && self.bridge_account.login_link().is_some() => {
                blocks.push(Block::Text(lines.join("\n")));
                lines.clear();
                blocks.push(Block::Section {
                    text: log_in.into(),
                    button: button(panel, Control::Login, "Log in", Style::Secondary),
                });
            }
            None => lines.push(log_in.into()),
        }
        lines.push(match guild {
            Some(guild) => format!("✅ In the guild **{}**{}", escaped(guild), self.rank_note()),
            None => format!(
                "❌ Invite {} to your guild{}",
                account.map_or("the bridge account".into(), |name| format!(
                    "**{}**",
                    escaped(name)
                )),
                if self.bridge_account.been_in_guild() {
                    ", then press Accept on the invitation in the log channel"
                } else {
                    ""
                }
            ),
        });
        lines.push(match channel {
            Some(channel) => format!("✅ Guild channel <#{channel}>"),
            None => "❌ Set the guild channel under 🗨️ Chat".into(),
        });
        lines.push("**Optional**".into());
        let optional = [
            (self.settings.log_channel().is_some(), "Log channel"),
            (!self.settings.officer_roles().is_empty(), "Officer roles"),
            (!self.settings.admin_roles().is_empty(), "Admin roles"),
            (self.settings.lookups(), "Hypixel API key"),
        ];
        for (done, label) in optional {
            let mark = if done { "✅" } else { "➖" };
            lines.push(format!("{mark} {label}"));
        }
        blocks.push(Block::Text(lines.join("\n")));
        blocks
    }

    // The private reply to an admin's Log in, while the bridge account waits for a login.
    pub(super) fn login_reply(&self) -> Option<Card> {
        let link = self.bridge_account.login_link()?;
        let mut text = format!("Open {link} and log in with the bridge account.");
        if let Some((_, code)) = link.split_once("otc=") {
            text.push_str(&format!("\nCode: **{code}**"));
        }
        Some(Card::titled("Microsoft login", &text, YELLOW))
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
