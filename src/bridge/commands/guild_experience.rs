use std::time::{Duration, Instant};

use super::player_commands::PlayerCommand;
use super::{CORRECTION_COOLDOWN, Category, Definition, Level, OPTIONAL_PLAYER, Run};
use crate::bridge::answer_style::thousands;
use crate::bridge::bold::bold;
use crate::bridge::directory::Player;
use crate::bridge::guild_data::GuildDataState;
use crate::bridge::hypixel_answers::Asked;
use crate::bridge::member_list::Membership;
use crate::bridge::{Action, Cause, CommandAnswer, Core, Requester};

// A stat command shows data that stands in for a failed read for less than a day.
const OLDEST: Duration = Duration::from_secs(86_400);

pub const GUILD_EXPERIENCE: Definition = Definition {
    category: Some(Category::Guild),
    arguments: &[OPTIONAL_PLAYER],
    ..Definition::new(
        "gexp",
        "Guild Experience",
        "Show a member's guild experience in 7 days",
        Level::Everyone,
        CORRECTION_COOLDOWN,
        Run::Chat(|core, invocation, now| {
            if let Some(text) = core.no_guild_experience() {
                return core.lookup_failure(&GUILD_EXPERIENCE, invocation.requester, text.into());
            }
            let command = PlayerCommand::GuildExperience;
            core.start_player_command(&GUILD_EXPERIENCE, invocation, command, false, now)
        }),
    )
};

impl Core {
    pub(super) fn guild_experience_of(
        &mut self,
        requester: Requester,
        player: Player,
        cause: Cause,
        now: Instant,
    ) -> Vec<Action> {
        // The account can leave its guild while the bridge looks up the player's name.
        if let Some(text) = self.no_guild_experience() {
            return self.lookup_failure(&GUILD_EXPERIENCE, requester, text.into());
        }
        if self.guild_data.failed_lately(now) {
            let state = self.guild_data.state();
            return self.show_guild_experience(requester, &player, state, now);
        }
        // Before the read, because a cached answer comes at once.
        (self.player_commands.experience_asked).push((requester, player));
        self.ask_guild_data(Asked::BySomebody, cause, now)
    }

    // The read of the guild data ended, also when it failed or a limit holds it back.
    pub(in crate::bridge) fn answer_guild_experience(
        &mut self,
        state: GuildDataState,
        now: Instant,
    ) -> Vec<Action> {
        std::mem::take(&mut self.player_commands.experience_asked)
            .into_iter()
            .flat_map(|(requester, player)| {
                self.show_guild_experience(requester, &player, state, now)
            })
            .collect()
    }

    fn show_guild_experience(
        &mut self,
        requester: Requester,
        player: &Player,
        state: GuildDataState,
        now: Instant,
    ) -> Vec<Action> {
        // The reads of a guild whose members don't count are dropped, so the kept one gets old.
        let refusal = self.members_refusal();
        let state = match refusal.map_or(state, |_| self.guild_data.state_without_read()) {
            GuildDataState::Old(at) if now - at >= OLDEST => GuildDataState::Failed,
            state => state,
        };
        let member = self.guild_data.member(player.uuid);
        let missing = match (state.waiting(), member) {
            (None, Some(_)) => None,
            (waiting, _) => refusal.or(waiting),
        };
        if let Some(why) = missing {
            return self.lookup_failure(&GUILD_EXPERIENCE, requester, why.into());
        }
        let name = player.name.plain();
        let line = match member {
            Some(member) => format!(
                "{} earned {} guild experience in 7 days.",
                bold(name),
                bold(thousands(member.experience))
            ),
            // The guild data can be from before the member joined.
            None if self.membership(player.uuid) == Membership::In => {
                format!("Hypixel's guild data doesn't have {name} yet.")
            }
            None => format!("{name} isn't in the guild."),
        };
        let answer = CommandAnswer::in_game(line).read_at(self.guild_data_age(state, now));
        self.answer(requester, answer)
    }
}
