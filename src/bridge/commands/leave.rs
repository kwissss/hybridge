use super::guild::{Guild, GuildInput, LineError, NameCheck, Reply, officer, plain};
use super::{Definition, Level};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::in_game::GameLine;
use crate::bridge::line_parser::LEFT_GUILD;
use crate::bridge::officer_actions::OfficerAction;

pub const LEAVE: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "leave",
        "Leave",
        "Make the bridge account leave its guild",
        &[],
        Guild {
            question: Some(leave_question),
            name_check: Some(&NameCheck {
                title: "Leave the guild",
                label: "Guild name",
                action: "leave it",
                wrong: "guild's name",
                doing: "Leaving",
                button: "Leave",
                cancelled: "leaving",
            }),
            names_guild: true,
            changes_guild: false,
            ..plain("g leave", leave_line, left)
        },
    )
};

// Without a known guild name, Hypixel's guild info shows it first.
fn leave_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    input.player = input.guild.unwrap_or_default().to_string();
    Ok(GameLine::fixed("g leave"))
}

fn left(reply: &Reply) -> bool {
    reply.line == LEFT_GUILD
}

fn leave_question(leave: &OfficerAction) -> String {
    format!(
        "Leave **{}**? Guild chat stops until the bridge account joins a guild again.",
        OutsideText::from(&leave.player)
    )
}
