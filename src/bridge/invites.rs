use std::time::Instant;

use super::commands::{failure_embed, guild};
use super::directory::{Player, Unknown, Waiting};
use super::embeds::{RED, unix};
use super::officer_actions::{OfficerAction, Reply, Work};
use super::{Action, Core, Interaction, Response};

// The guild invites that officers send through the bridge.
#[derive(Default)]
pub(super) struct Invites {
    // An invite, and the interaction whose deferred response it edits.
    pub(super) finding: Waiting<(Box<OfficerAction>, Interaction)>,
}

impl Core {
    // The gate of an invite that waits for the player directory.
    pub(super) fn find_invite_uuid(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let Reply::New(interaction) = reply else {
            return vec![];
        };
        let deferred = Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: true },
        };
        let player = action.player.clone();
        self.invites
            .finding
            .push(&player, (Box::new(action), interaction));
        std::iter::once(deferred)
            .chain(self.find_uuid(&player, now))
            .collect()
    }

    // A member or a banned player would only waste the invite, so it does not go out.
    pub(super) fn invite_found(
        &mut self,
        mut action: OfficerAction,
        interaction: Interaction,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let refuse = |action: &OfficerAction, text: &str| {
            vec![
                Action::EditResponse {
                    token: interaction.token.clone(),
                    embed: failure_embed(action.definition.title, text),
                },
                action.audit(text, RED),
            ]
        };
        let Player { uuid, name } = match found {
            Ok(player) => player,
            Err(unknown) => return refuse(&action, &unknown.text()),
        };
        // Without a member list, a member's last seen time shows that they are in the guild.
        let member = self
            .roster_lists(&uuid)
            .unwrap_or_else(|| self.last_seen.has(&uuid));
        if member {
            return refuse(&action, &guild::already_member(&name));
        }
        if let Some(ban) = self.bans.of(&uuid) {
            let ends = match ban.until {
                Some(until) => format!("until <t:{}:f>", unix(until)),
                None => "without an end".into(),
            };
            let text = format!(
                "{name} is banned {ends}. Lift the ban with /unban to invite them. Reason: {}",
                ban.reason
            );
            return refuse(&action, &text);
        }
        let line = self.guild_line(action.definition, &name, "");
        action.player = name;
        action.work = Work::Invite {
            line,
            uuid: Some(uuid),
        };
        self.pass_gates(action, Reply::Deferred(interaction), now)
    }
}
