use super::approval_cards::RequestWords;
use super::guild::{
    Credited, Done, Guild, GuildInput, LineError, NameCheck, RankChange, Reply, Second, in_guild,
    names_player, officer, plain, player,
};
use super::{Argument, Definition, Kind, MEMBER_OR_UUID};
use crate::bridge::cards::RED;
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::GameLine;
use crate::bridge::limits::DailyLimit;
use crate::bridge::line_parser::Subject;
use crate::bridge::officer_actions::OfficerAction;
use crate::bridge::officer_answers::{HypixelAnswer, reason_fact};
use crate::bridge::{Mark, Settings};

// The characters of a UUID without dashes.
const PLAIN_UUID_LENGTH: usize = 32;

pub const KICK: Definition = Definition {
    limit: Some(DailyLimit::Kick),
    approval: Some(Settings::kick_approval),
    request: Some(&RequestWords {
        asks: "Kick",
        noun: "kick",
        doing: "Kicking",
        done: "kicked",
        place: " from the guild",
    }),
    ..officer(
        "kick",
        "Kick",
        "Kick a member from the guild",
        &[
            MEMBER_OR_UUID,
            Argument {
                name: "reason",
                description: "The reason",
                max_length: 100,
                required: true,
                kind: Kind::Text,
            },
        ],
        Guild {
            question: Some(kick_question),
            name_check: Some(&NameCheck {
                title: "Kick the player",
                label: "Player name",
                action: "kick them",
                wrong: "player's name",
                doing: "Kicking",
                button: "Kick",
                cancelled: "the kick of",
            }),
            success: |answer| (kicked_text(answer), RED),
            rank: Some(RankChange::Kept),
            player_check: Some(in_guild),
            done: Some(Done::Entry {
                header: "Member kicked",
                icon: Mark::Kicked,
                color: RED,
            }),
            permission: Some(GamePermission::Kick),
            second: Second::Reason,
            credit: Credited::Kicker,
            ..plain("g kick", kick_line, kicked)
        },
    )
};

fn kick_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    let player = player(input)?;
    // A kick after a ban can have the UUID where this line has the name, so a reason fits both.
    let spare = PLAIN_UUID_LENGTH - player.len();
    GameLine::free_text(
        &format!("g kick {player}"),
        &input.second,
        spare,
        input.filtered_words,
    )
    .map_err(LineError::Reason)
}

const KICKED: &str = " was kicked from the guild by ";

fn kicked(reply: &Reply) -> bool {
    reply.by_bridge && names_player(reply, &Subject::First, &[KICKED])
}

fn kicked_text(answer: &HypixelAnswer) -> Option<String> {
    let (player, _) = answer.line.split_once(KICKED)?;
    let player = answer.named(player)?;
    Some(format!("Hybridge kicked {player} from the guild."))
}

fn kick_question(kick: &OfficerAction) -> String {
    format!(
        "Do you want to kick {} from the guild?\n{}",
        kick.shown_player(),
        reason_fact(&kick.reason)
    )
}
