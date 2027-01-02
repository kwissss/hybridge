use std::time::Instant;

use super::guild::{Guild, GuildInput, LineError, NameCheck, Reply, officer, plain};
use super::moderation::PassedCommand;
use super::{Definition, Level};
use crate::bridge::cards::{GREEN, YELLOW};
use crate::bridge::discord_text::OutsideText;
use crate::bridge::head_emojis::HEAD_GAP;
use crate::bridge::in_game::GameLine;
use crate::bridge::officer_actions::{OfficerAction, Work};
use crate::bridge::officer_answers::answer_card;
use crate::bridge::officer_replies;
use crate::bridge::outage::Outage;
use crate::bridge::refusals::HOURGLASS;
use crate::bridge::{Action, Core, Logout};

// Like a moderation command, a logout asks for a typed name first and leaves an entry in the log
// channel. After a saved login failed, the name can be unknown, and then a button is enough.
pub const LOGOUT: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "logout",
        "Log out",
        "Log the bridge account out and get a new login link",
        &[],
        Guild {
            question: Some(logout_question),
            name_check: Some(&NameCheck {
                title: "Log out the bridge account",
                label: "Account name",
                action: "log it out",
                wrong: "bridge account's name",
                doing: "Logging out",
                button: "Log out",
                cancelled: "the logout of",
            }),
            offline: true,
            logs_out: true,
            changes_guild: false,
            ..plain("logout", logout_line, never)
        },
    )
};

pub(super) const NO_ACCOUNT: &str =
    "No bridge account is logged in. Press Log in on /config once it shows.";

// A login in progress already waits for its link, so there is nothing to log out.
fn logout_line(input: &mut GuildInput) -> Result<GameLine, LineError> {
    let account = input.account.ok_or(NO_ACCOUNT)?;
    input.player = account.to_string();
    Ok(GameLine::fixed(""))
}

// No reply of Hypixel's marks a success; a refusal or the timeout answers.
fn never(_: &Reply) -> bool {
    false
}

fn logout_question(logout: &OfficerAction) -> String {
    format!(
        "Log out **{}**? Guild chat stops until someone logs in with the new link.",
        OutsideText::from(&logout.player)
    )
}

impl Core {
    pub(super) fn ask_to_remove_saved_login(
        &mut self,
        command: PassedCommand,
        now: Instant,
    ) -> Vec<Action> {
        let action = OfficerAction {
            question: Some(|_| {
                "The saved login doesn't work. Remove it and get a new login link?".into()
            }),
            ..self.asked(
                command.definition,
                &command.arguments,
                command.officer,
                Work::RemoveSavedLogin,
            )
        };
        self.pass_gates(action, command.reply, now)
    }

    // The question can be old, so the login may have changed since.
    pub(in crate::bridge) fn remove_saved_login(
        &mut self,
        request: OfficerAction,
        reply: officer_replies::Reply,
    ) -> Vec<Action> {
        if !self.bridge_account.may_remove_saved_login() {
            let why = self.saved_login_kept();
            let (answer, _) = self.answer_in_place(reply, self.refusal(why.as_str()));
            return answer
                .into_iter()
                .chain([request.refused_entry(&why)])
                .collect();
        }
        self.bridge_account.logged_out();
        self.connections.try_started();
        self.connections.outage = Outage::default();
        let text = format!(
            "{HOURGLASS}{HEAD_GAP}Removing the saved login. {}",
            self.link_follows()
        );
        let (answer, reply) = self.answer_in_place(reply, answer_card(text, YELLOW));
        self.login_replies.logout = Some((Logout::SavedLogin, reply));
        answer
            .into_iter()
            .chain([
                request.ran_entry("Removed the saved login. A new login starts."),
                Action::Logout(Logout::SavedLogin),
            ])
            .collect()
    }

    fn saved_login_kept(&self) -> String {
        if let Some(name) = self.bridge_account.name() {
            return login_stays_text(name);
        }
        if self.bridge_account.login_link().is_some() {
            return "There is a new login link already. Press Log in on /config.".into();
        }
        let why = match self.login_replies.logout {
            Some(_) => "The saved login is removed already.",
            None => "The login changed in the meantime, so nothing was removed.",
        };
        format!("{why} Press Log in on /config once it shows.")
    }

    // The saved login worked just before the removal, so no link comes for its reply.
    pub(in crate::bridge) fn saved_login_stays(&mut self) -> Option<Action> {
        let (_, reply) = self
            .login_replies
            .logout
            .take_if(|(logout, _)| *logout == Logout::SavedLogin)?;
        let text = login_stays_text(self.bridge_account.name()?);
        self.answer_officer(reply, answer_card(text, GREEN))
    }

    pub(super) fn link_follows(&self) -> &'static str {
        match self.access().log_channel() {
            Some(_) => "The login link follows here and in the log channel.",
            None => "The login link follows here.",
        }
    }
}

fn login_stays_text(account: &OutsideText) -> String {
    format!("The bridge logged in as **{account}**, so the saved login stays.")
}
