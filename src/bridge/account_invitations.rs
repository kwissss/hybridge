use std::time::Instant;

use super::bridge_account::BridgeAccount;
use super::chat_line::Invitation;
use super::commands::accept::ACCEPT;
use super::commands::guild;
use super::discord_text::OutsideText;
use super::log_entry::LogEntry;
use super::{Action, AlertKind, Core, Mark, YELLOW};

enum Invited {
    Ignore,
    AskAdmins,
    Accept,
}

impl BridgeAccount {
    // Any player can invite the bridge account, so only an account that was never in a guild
    // takes the first invitation at once, for the setup. /leave undoes a wrong one. During that
    // join, Hypixel could read another accept as accepting a join request.
    fn invited(&self) -> Invited {
        if self.in_guild() {
            Invited::Ignore
        } else if self.been_in_guild || self.joining || self.accepting {
            Invited::AskAdmins
        } else {
            Invited::Accept
        }
    }
}

pub(super) fn accepted(invitation: &Invitation, color: u32) -> LogEntry {
    LogEntry::new(Mark::Joined, "Invitation accepted", color)
        .fact("Guild", &invitation.guild)
        .fact("Inviter", OutsideText::from(&invitation.inviter.name))
}

impl Core {
    // An invitation of the account, which ends at `until`, or the invitations that came while it was
    // offline, without a time.
    pub(super) fn account_invited(
        &mut self,
        invitations: &[Invitation],
        until: Option<Instant>,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        for invitation in invitations {
            let line = self.guild_line(&ACCEPT, &invitation.accept_as, None, "");
            let Ok(line) = line else {
                continue;
            };
            match self.bridge_account.invited() {
                Invited::Ignore => {}
                Invited::AskAdmins => {
                    actions.extend(self.ask_about_invitation(invitation, until, now))
                }
                Invited::Accept => {
                    self.bridge_account.accepting = true;
                    self.send_queue.push(guild::of(&ACCEPT).kind, line);
                    let entry = accepted(invitation, YELLOW).fact("By", "Setup");
                    actions.push(Action::alert(AlertKind::InvitationAccepted, entry));
                }
            }
        }
        actions
    }
}
