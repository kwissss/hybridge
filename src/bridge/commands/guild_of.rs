use std::collections::HashMap;
use std::time::Instant;

use super::player_commands::PlayerCommand;
use super::seen::counts;
use super::{CORRECTION_COOLDOWN, Category, Definition, Invocation, Level, PLAYER, Run};
use crate::bridge::answer_style::{duration, plural};
use crate::bridge::asking::Asking;
use crate::bridge::bold::{bold, on_discord};
use crate::bridge::directory::Player;
use crate::bridge::guild_api::PlayerGuild;
use crate::bridge::lookup_answers::NO_API_KEY;
use crate::bridge::member_list::Membership;
use crate::bridge::questions::Question;
use crate::bridge::shown_name::ShownName;
use crate::bridge::{Action, Cause, CommandAnswer, Core, PlayerUuid, Requester, unix};

pub const GUILD_OF: Definition = Definition {
    other_names: &["gof"],
    category: Some(Category::Guild),
    arguments: &[PLAYER],
    ..Definition::new(
        "guildof",
        "Guild of a player",
        "Show which guild a player is in",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(guild_of),
    )
};

// None for a player in no guild.
type Found = Result<Option<PlayerGuild>, String>;

#[derive(Default)]
pub(in crate::bridge) struct GuildOfCommands {
    asking: Asking<(Requester, ShownName)>,
    // The last answer about each player, with its time. Any member can cause a read, so a failed
    // one counts for a while too.
    answers: HashMap<PlayerUuid, (Instant, Found)>,
}

fn guild_of(core: &mut Core, invocation: Invocation, now: Instant) -> Vec<Action> {
    let asked = invocation.named_player();
    let requester = invocation.requester;
    let Some(asked) = asked else {
        let prefix = core.settings.command_prefix();
        let text = format!("Name a player, for example {prefix}guildof PolarBlunk.");
        return core.lookup_failure(&GUILD_OF, requester, text);
    };
    let cause = Cause::command(&GUILD_OF, &invocation.caller);
    let command = PlayerCommand::GuildOf;
    core.run_player_command(&GUILD_OF, requester, asked, command, cause, now)
}

impl Core {
    pub(super) fn guild_of_player(
        &mut self,
        requester: Requester,
        Player { uuid, name }: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        if let Some(guild) = self.own_guild_of(uuid) {
            let answer = self.guild_answer(&name, &guild, now);
            return self.answer(requester, answer);
        }
        if !self.settings.lookups() {
            return self.lookup_failure(&GUILD_OF, requester, NO_API_KEY.into());
        }
        if let Some((at, found)) = self.lookup_commands.guild_of.answers.get(&uuid)
            && counts(*at, found, now)
            && (found.is_ok() || !self.is_limited(&Question::GuildOf(uuid), now))
        {
            let kept = (*at, found.clone());
            return self.show_guild_of(requester, &name, &kept, now);
        }
        let on_its_way = self.lookup_commands.guild_of.asking.has(uuid);
        self.lookup_commands
            .guild_of
            .asking
            .push(uuid, (requester, name));
        if on_its_way {
            return vec![];
        }
        self.ask_hypixel(Question::GuildOf(uuid), cause, now)
    }

    // What the bridge knows about a member of its own guild. The member list stays after the bridge
    // account left its guild, so it counts only inside one.
    fn own_guild_of(&self, uuid: PlayerUuid) -> Option<PlayerGuild> {
        if !self.bridge_account.in_guild() || self.membership(uuid) != Membership::In {
            return None;
        }
        Some(PlayerGuild {
            name: self.current_guild()?.clone(),
            members: self.listed_members().len(),
            rank: self.listed_rank(uuid).cloned(),
            joined: self.join_dates.of(uuid).map(|date| date.joined),
        })
    }

    pub(in crate::bridge) fn guild_of_read(
        &mut self,
        uuid: PlayerUuid,
        found: Found,
        now: Instant,
    ) -> Vec<Action> {
        let answers = &mut self.lookup_commands.guild_of.answers;
        answers.retain(|_, (at, found)| counts(*at, found, now));
        let kept = (now, found);
        answers.insert(uuid, kept.clone());
        self.guild_of_answered(uuid, &kept, now)
    }

    pub(in crate::bridge) fn guild_of_answered(
        &mut self,
        uuid: PlayerUuid,
        kept: &(Instant, Found),
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for (requester, name) in self.lookup_commands.guild_of.asking.collect(uuid) {
            actions.extend(self.show_guild_of(requester, &name, kept, now));
        }
        actions
    }

    fn show_guild_of(
        &mut self,
        requester: Requester,
        name: &ShownName,
        (read, found): &(Instant, Found),
        now: Instant,
    ) -> Vec<Action> {
        let answer = match found {
            Ok(Some(guild)) => self.guild_answer(name, guild, now),
            Ok(None) => CommandAnswer::in_game(format!("{} is in no guild.", name.plain())),
            Err(text) => return self.lookup_failure(&GUILD_OF, requester, text.clone()),
        };
        let age = self.data_age(*read, now);
        self.answer(requester, answer.read_at(age))
    }

    fn guild_answer(&self, name: &ShownName, guild: &PlayerGuild, now: Instant) -> CommandAnswer {
        let mut line = format!("{} is in {}", bold(name.plain()), bold(guild.name.plain()));
        if let Some(rank) = &guild.rank {
            line.push_str(&format!(" as {}", rank.as_str()));
        }
        line.push_str(&format!(", {}", plural(guild.members as u64, "member")));
        let Some(joined) = guild.joined else {
            return CommandAnswer::in_game(line).outside();
        };
        let ago = (self.wall_time(now).duration_since(joined)).unwrap_or_default();
        let post = format!("{}, joined <t:{}:R>", on_discord(&line), unix(joined));
        let line = format!("{line}, joined {} ago", duration(ago));
        CommandAnswer::in_game(line).posted_as(post).outside()
    }
}
