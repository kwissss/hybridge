use super::Core;
use super::cards::unix;
use super::chat_line::{self, ChatLine, ListLine};
use super::discord_text::OutsideText;

// Hypixel's limit of members in a guild, as /g info shows it: "Members: 56/125".
const MEMBER_LIMIT: u32 = 125;

// The guild's name and size as the last member list showed them.
#[derive(Default)]
pub(super) struct ListedGuild {
    name: Option<OutsideText>,
    members: Option<u32>,
    online: Option<u32>,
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
            let guild = &mut self.listed_guild;
            guild.name = Some(name.into());
            guild.members = Some(total);
            guild.online = Some(online);
        }
    }

    // The guild's name, and under it a line about the guild, while the account is in it.
    pub(super) fn overview_title(&self) -> String {
        let (guild, info) = (&self.listed_guild, &self.guild_info);
        match &guild.name {
            Some(name) if !self.bridge_account.outside_guild() => {
                let about: Vec<String> = [
                    Some("Hybridge settings".to_string()),
                    info.level.map(|level| format!("Level {level}")),
                    guild
                        .members
                        .map(|members| format!("{members}/{MEMBER_LIMIT} members")),
                    guild.online.map(|online| format!("{online} online")),
                    info.created
                        .map(|created| format!("since <t:{}:D>", unix(created))),
                ]
                .into_iter()
                .flatten()
                .collect();
                format!("## {name}\n-# {}", about.join(" · "))
            }
            _ => "## Hybridge settings".into(),
        }
    }
}
