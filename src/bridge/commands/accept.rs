use super::guild::{
    Credited, Done, Guild, GuildInput, LineError, Reply, names_player, officer, plain, player,
};
use super::{Definition, PLAYER_OR_MENTION};
use crate::bridge::Mark;
use crate::bridge::cards::GREEN;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::Subject;
use crate::bridge::officer_answers::HypixelAnswer;

// The notice of an accepted request names no one who acted.
pub const ACCEPT: Definition = officer(
    "accept",
    "Accept",
    "Accept a player's request to join the guild",
    &[PLAYER_OR_MENTION],
    Guild {
        explain: accept_explained,
        success: |answer| (accepted_text(answer), GREEN),
        refusal: not_accepted,
        credit: Credited::Nobody,
        done: Some(Done::Entry {
            header: "Join request accepted",
            icon: Mark::Joined,
            color: GREEN,
        }),
        permission: Some(GamePermission::Invite),
        accepts_join_request: true,
        ..plain("g accept", accept_line, accepted)
    },
);

pub(super) fn accept_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    Ok(GameLine::checked(format!("g accept {}", player(input)?)))
}

fn accepted(reply: &Reply) -> bool {
    names_player(reply, &Subject::First, &[" joined the guild!"])
}

// Without a join request, Hypixel reads /guild accept as accepting an invitation to the
// player's guild, and its refusal is about the bridge account, not the player.
fn accept_explained(player: &str, reply: String) -> String {
    if reply == NO_REQUEST {
        return format!("{player}{HAS_NO_REQUEST}");
    }
    reply
}

const NO_REQUEST: &str = "Already in a guild!";
const HAS_NO_REQUEST: &str = " has no request to join the guild.";

fn accepted_text(answer: &HypixelAnswer) -> Option<String> {
    let player = answer.named_between("", " joined the guild!")?;
    Some(format!("Hybridge accepted {player} into the guild."))
}

fn not_accepted(answer: &HypixelAnswer) -> Option<String> {
    (answer.line == NO_REQUEST).then(|| format!("{}{HAS_NO_REQUEST}", answer.player()))
}
