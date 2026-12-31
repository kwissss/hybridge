use super::guild::{Guild, GuildInput, LineError, NameCheck, Reply, officer, plain};
use super::{Definition, Level};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::in_game::GameLine;

// Like a moderation command, a logout asks for a typed name first and leaves an audit entry.
pub const LOGOUT: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "logout",
        "Log out",
        "Log the bridge account out and get a new login link",
        &[],
        Guild {
            question: Some(logout_question),
            name_check: Some(NameCheck {
                title: "Log out the bridge account",
                label: "Account name",
                action: "log it out",
                wrong: "bridge account's name",
                doing: "Logging out",
            }),
            offline: true,
            logs_out: true,
            changes_guild: false,
            ..plain("logout", logout_line, never)
        },
    )
};

// A login in progress already waits for its link, so there is nothing to log out.
fn logout_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    let account = input
        .account
        .ok_or("No bridge account is logged in. Press Log in on /config once it shows.")?;
    input.player = account.to_string();
    Ok(GameLine::fixed(""))
}

// No reply of Hypixel's marks a success; a refusal or the timeout answers.
fn never(_: &Reply) -> bool {
    false
}

fn logout_question(account: &str, _: &str) -> String {
    format!(
        "Log out **{}**? Guild chat stops until someone logs in with the new link.",
        OutsideText::from(account)
    )
}
