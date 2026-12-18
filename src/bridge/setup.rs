use super::cards::escaped;
use super::commands::Level;
use super::{Card, Core, GREEN, YELLOW};

impl Core {
    // The setup checklist for the overview, or nothing once the required steps are done.
    // Whoever opens the login link picks the bridge account, so only admins see it.
    pub(super) fn setup_checklist(&self, level: Level) -> Vec<String> {
        let account = self.bridge_account.name();
        let guild = self.bridge_account.current_guild();
        let channel = self.settings.guild_channel();
        if account.is_some() && guild.is_some() && channel.is_some() {
            return Vec::new();
        }
        let mut lines = vec!["**Setup**".to_string()];
        match account {
            Some(name) => lines.push(format!("✅ Logged in as **{}**", escaped(name))),
            None => {
                lines.push("❌ Log in the bridge account".into());
                if let (Level::Admin, Some(link)) = (level, self.bridge_account.login_link()) {
                    lines.push(format!("Open {link} and log in with the bridge account."));
                    if let Some((_, code)) = link.split_once("otc=") {
                        lines.push(format!("Code: **{code}**"));
                    }
                }
            }
        }
        lines.push(match guild {
            Some(guild) => {
                let rank = self.account_rank().map(|rank| format!(" as {rank}"));
                format!(
                    "✅ In the guild **{}**{}",
                    escaped(guild),
                    rank.unwrap_or_default()
                )
            }
            None => format!(
                "❌ Invite {} to your guild",
                account.map_or("the bridge account".into(), |name| format!(
                    "**{}**",
                    escaped(name)
                ))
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
        lines
    }

    // The card in a new log channel, so admins see the bridge's state without the container log.
    pub(super) fn status_card(&self) -> Card {
        let connected = |up: bool| if up { "connected" } else { "not connected" };
        let account = self
            .bridge_account
            .name()
            .map_or("not logged in".into(), escaped);
        let guild = match self.bridge_account.current_guild() {
            Some(guild) => {
                let rank = self.account_rank().map(|rank| format!(" ({rank})"));
                format!("{}{}", escaped(guild), rank.unwrap_or_default())
            }
            None => "none".into(),
        };
        let mut facts = vec![
            (
                "Hypixel".into(),
                connected(self.connections.minecraft()).into(),
            ),
            (
                "Discord".into(),
                connected(self.connections.discord()).into(),
            ),
            ("Bridge account".into(), account),
            ("Guild".into(), guild),
        ];
        let problems: Vec<String> = self
            .not_relaying()
            .map(String::from)
            .into_iter()
            .chain(self.problems())
            .collect();
        let color = if problems.is_empty() {
            GREEN
        } else {
            facts.push(("Problems".into(), problems.join("\n")));
            YELLOW
        };
        Card::titled("Bridge status", "", color).with_facts(facts)
    }

    fn account_rank(&self) -> Option<&str> {
        self.listed_rank(self.bridge_account.uuid()?)
    }
}
