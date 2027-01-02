// The alerts about where the bridge account stands in Hypixel.
use super::bridge_account::BridgeAccount;
use super::discord_text::OutsideText;
use super::head_places::in_code;
use super::log_entry::LogEntry;
use super::{GREEN, Mark, RED};

const UNHEARD: &str = "Discord messages don't reach the game.";

impl BridgeAccount {
    pub(super) fn joined_entry(&self, guild: Option<&OutsideText>) -> LogEntry {
        let entry = LogEntry::new(Mark::Joined, "Bridge account joined a guild", GREEN);
        match guild {
            Some(guild) => entry.fact("Guild", guild),
            None => entry.fact_if("Account", self.name()),
        }
    }

    // `guild` is the one that the account should be in.
    pub(super) fn outside_entry(&self, guild: Option<&OutsideText>) -> LogEntry {
        LogEntry::new(Mark::Error, "Bridge account not in a guild", RED)
            .fact("Effect", UNHEARD)
            .fact("What to do", self.ways_into(guild))
    }

    fn ways_into(&self, guild: Option<&OutsideText>) -> String {
        let account = self
            .name()
            .map_or("<bridge account>".into(), |name| in_code(name.plain()));
        // An account that was never in a guild accepts its first invitation by itself.
        let accept = match self.been_in_guild() {
            true => " Then press Accept in the log channel.",
            false => "",
        };
        let mut ways = format!(
            "Invite the account in the game.{accept}\n{}",
            block(&format!("/g invite {account}"))
        );
        if let Some(guild) = guild {
            ways.push_str(&format!(
                "\nOr ask to join on Discord.\n{}\nIf the guild has to accept the request, accept it in the game.\n{}",
                block(&format!("/join {}", in_code(guild.plain()))),
                block(&format!("/g accept {account}")),
            ));
        }
        ways
    }
}

fn block(command: &str) -> String {
    format!("```\n{command}\n```")
}

pub(super) fn muted_entry(reply: &OutsideText) -> LogEntry {
    LogEntry::new(Mark::Error, "Bridge account muted", RED)
        .fact("Effect", UNHEARD)
        .fact("Hypixel says", reply)
}

pub(super) fn unmuted_entry() -> LogEntry {
    LogEntry::new(Mark::Success, "Bridge account no longer muted", GREEN)
        .fact("Effect", "Discord messages reach the game again.")
}

pub(super) fn guild_master_entry() -> LogEntry {
    LogEntry::new(Mark::Warning, "Bridge account is Guild Master", RED)
        .fact("Effect", "Whoever controls the account controls the guild.")
        .fact("What to do", "Give the rank to a player you trust.")
}
