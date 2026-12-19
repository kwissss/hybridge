use super::Core;
use super::cards::escaped;
use super::chat_line::{self, ChatLine, ListLine};

// Hypixel's limit of members in a guild, as /g info shows it: "Members: 56/125".
const MEMBER_LIMIT: u32 = 125;

// The guild's name and size as the last member list showed them.
pub(super) struct ListedGuild {
    name: String,
    total: u32,
    online: u32,
}

impl Core {
    // A list without the name or a count leaves the last one.
    pub(super) fn guild_listed(&mut self, lines: &[&str]) {
        let (mut name, mut total, mut online) = (None, None, None);
        for line in lines {
            match chat_line::parse(line) {
                Some(ChatLine::List(ListLine::Name(listed))) => name = Some(listed),
                Some(ChatLine::List(ListLine::Total(count))) => total = Some(count),
                Some(ChatLine::List(ListLine::Online(count))) => online = Some(count),
                _ => {}
            }
        }
        if let (Some(name), Some(total), Some(online)) = (name, total, online) {
            self.listed_guild = Some(ListedGuild {
                name,
                total,
                online,
            });
        }
    }

    // The guild's name, and under it a line about the guild, while the account is in it.
    pub(super) fn overview_title(&self) -> String {
        match &self.listed_guild {
            Some(guild) if !self.bridge_account.outside_guild() => {
                let about = [
                    "Hybridge settings".to_string(),
                    format!("{}/{MEMBER_LIMIT} members", guild.total),
                    format!("{} online", guild.online),
                ];
                format!("## {}\n-# {}", escaped(&guild.name), about.join(" · "))
            }
            _ => "## Hybridge settings".into(),
        }
    }
}
