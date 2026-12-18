use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::commands::{failure_embed, guild};
use super::directory::{Missing, Player, Unknown, Waiting};
use super::embeds::{RED, unix};
use super::officer_actions::{Invitee, OfficerAction, Reply, Work};
use super::runner::Outcome;
use super::{Action, Core, Interaction, Response};

// Hypixel keeps an offline invite until the player comes online, which the bridge cannot see,
// so it keeps the officer as long as a waitlist offer holds a slot.
const OFFLINE_INVITE_KEPT: Duration = Duration::from_secs(24 * 3600);

// The guild invites that officers sent through the bridge, so the join notice names them.
#[derive(Default)]
pub(super) struct Invites {
    // The officer's label and the end of Hypixel's invite, by the player's UUID.
    sent: HashMap<String, (String, Instant)>,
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
            Err(Unknown {
                missing: Missing::Unavailable,
                ..
            }) => {
                let Work::Invite { invitee, .. } = &mut action.work else {
                    unreachable!("only an invite waits in invites.finding")
                };
                *invitee = Invitee::Unavailable;
                return self.pass_gates(action, Reply::Deferred(interaction), now);
            }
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
            invitee: Invitee::Found(uuid),
        };
        self.pass_gates(action, Reply::Deferred(interaction), now)
    }

    pub(super) fn keep_invite(&mut self, action: &OfficerAction, outcome: &Outcome, now: Instant) {
        let (
            Work::Invite {
                invitee: Invitee::Found(uuid),
                ..
            },
            Outcome::Answered(reply),
        ) = (&action.work, outcome)
        else {
            return;
        };
        let kept = match *reply == guild::offline_invite(&action.player) {
            true => OFFLINE_INVITE_KEPT,
            false => guild::INVITE_LASTS,
        };
        let sent = &mut self.invites.sent;
        sent.retain(|_, (_, until)| *until > now);
        let label = format!("{} (Discord)", action.officer.name);
        sent.insert(uuid.clone(), (label, now + kept));
    }

    // The officer whose invite the player took, once.
    pub(super) fn inviter_of(&mut self, player: &str, now: Instant) -> Option<String> {
        let uuid = self.uuid_of(player)?.to_string();
        let (label, until) = self.invites.sent.remove(&uuid)?;
        (now < until).then_some(label)
    }
}
