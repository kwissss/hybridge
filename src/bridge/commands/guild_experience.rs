use std::time::{Duration, Instant};

use super::guild::cannot_tell;
use super::list::NOT_READ;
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
            return self.show_guild_experience(requester, &player, state, None, now);
        }
        // Before the read, because a cached answer comes at once.
        (self.player_commands.experience_asked).push((requester, player));
        self.ask_guild_data(Asked::BySomebody, cause, now)
    }

    // The read of the guild data ended, also when it failed or a limit holds it back.
    pub(in crate::bridge) fn answer_guild_experience(
        &mut self,
        state: GuildDataState,
        limit: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        std::mem::take(&mut self.player_commands.experience_asked)
            .into_iter()
            .flat_map(|(requester, player)| {
                self.show_guild_experience(requester, &player, state, limit, now)
            })
            .collect()
    }

    fn show_guild_experience(
        &mut self,
        requester: Requester,
        player: &Player,
        state: GuildDataState,
        limit: Option<&str>,
        now: Instant,
    ) -> Vec<Action> {
        // The reads of a guild whose members don't count are dropped, so the kept one gets old.
        let refusal = self.members_refusal();
        let state = match refusal.map_or(state, |_| self.guild_data.state_without_read()) {
            GuildDataState::Old(at) if now - at >= OLDEST => GuildDataState::Failed,
            state => state,
        };
        let member = self.guild_data.member(player.uuid);
        let missing = match (state.waiting_with(limit), member) {
            (None, Some(_)) => None,
            (waiting, _) => refusal.or(waiting),
        };
        if let Some(why) = missing {
            return self.lookup_failure(&GUILD_EXPERIENCE, requester, why.into());
        }
        let name = player.name.plain();
        let answer = CommandAnswer::in_game;
        // The kept guild data can still have a player whose leave the bridge missed. While another
        // guild waits for an admin, the member list can be the one of that guild.
        let member = member.filter(|_| refusal.is_some() || !self.surely_left(player.uuid));
        let answer = match (member, self.membership(player.uuid)) {
            (Some(member), _) => answer(format!(
                "{} earned {} guild experience in 7 days.",
                bold(name),
                bold(thousands(member.experience))
            ))
            .read_at(self.guild_data_age(state, now)),
            // The guild data can be from before the member joined.
            (None, Membership::In) => {
                answer(format!("Hypixel's guild data doesn't have {name} yet."))
                    .read_at(self.guild_data_age(state, now))
            }
            (None, Membership::Outside) => answer(format!("{name} isn't in the guild.")),
            (None, Membership::Unknown) => answer(NOT_READ.into()),
            (None, Membership::MaybeRenamed) => answer(cannot_tell(name)),
        };
        self.answer(requester, answer)
    }
}
