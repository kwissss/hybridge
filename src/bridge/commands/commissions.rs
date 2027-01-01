use super::Definition;
use super::player_commands::PlayerCommand;
use super::profile_lookups::lookup;
use crate::bridge::answer_style::noun;
use crate::bridge::bold::bold;
use crate::bridge::gains::Count;
use crate::bridge::other_counts::{AchievementCount, OtherCount};
use crate::bridge::player_api::Achievements;

pub const COMMISSIONS: Definition = Definition {
    // Hypixel counts the commissions of all the player's profiles together.
    takes_profile: false,
    ..lookup(
        "commissions",
        &["comms", "commission", "comm"],
        "Commissions",
        "Show how many mining commissions a player did",
        |core, invocation, now| {
            let count = AchievementCount {
                definition: &COMMISSIONS,
                count: Box::new(|player| {
                    OtherCount::new(
                        |found: &Achievements| found.commissions,
                        |_| move |count| Ok(commissions_line(&player, count)),
                    )
                }),
            };
            let command = PlayerCommand::AchievementCount(count);
            core.start_player_command(&COMMISSIONS, invocation, command, true, now)
        },
    )
};

fn commissions_line(player: &str, count: Count) -> String {
    if count.number == 0 {
        return format!("{player} has done no mining commissions.");
    }
    let commissions = noun(count.number, "mining commission", "mining commissions");
    format!("{} has done {} {commissions}.", bold(player), count.bold())
}
