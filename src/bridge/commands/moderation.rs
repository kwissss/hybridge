use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::accept::{ACCEPT, accept_line};
use super::approvals::PendingApproval;
use super::guild::{
    self, Credited, Guild, GuildInput, LineError, RankChange, Second, officer, plain,
};
use super::join::joined;
use super::leave::leave_question;
use crate::bridge::bridge_account::Accept;
use crate::bridge::cards::{RED, YELLOW};
use crate::bridge::chat_line::Invitation;
use crate::bridge::commands::{self, Definition, Level, ModerationCommand, PLAYER, audit_entry};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_info::GuildInfoRead;
use crate::bridge::in_game::GameLine;
use crate::bridge::officer_actions::{Asker, Lookup, OfficerAction, Via, Work};
use crate::bridge::officer_replies::Reply;
use crate::bridge::rank_limits::RankAsked;
use crate::bridge::{
    Action, AlertKind, Button, Card, Core, Interaction, Kick, MessageRef, Press, Response,
    durations,
};

const INVITATION_ACCEPT: &str = "invitation-accept:";

// What the Accept button of an invitation runs. It is no command, but it runs as an officer
// action, which takes a definition. Its name is the game line, which the audit entry shows.
const INVITATION: Definition = Definition {
    level: Level::Admin,
    ..officer(
        "g accept",
        "Accept invitation",
        "Make the bridge account join the guild that invited it",
        &[PLAYER],
        Guild {
            credit: Credited::Nobody,
            done: Some("Invitation accepted"),
            ..plain("g accept", accept_line, joined)
        },
    )
};

// The invitation that the Accept button accepts, as `invitation_alert` writes it.
pub(in crate::bridge) fn invitation_button(id: &str) -> Option<&str> {
    id.strip_prefix(INVITATION_ACCEPT)
}

// Asks the admins, because only they know whether the guild is theirs.
pub(in crate::bridge) fn invitation_alert(invitation: &Invitation) -> Action {
    let text = format!(
        "**{}** invited the bridge account to join **{}**. Accept only if it's your guild.",
        invitation.inviter, invitation.guild
    );
    let button = Button {
        // Player names hold no colons, and the guild's name goes last. The button carries the
        // invitation, so its audit entry names it after a restart too.
        id: format!(
            "{INVITATION_ACCEPT}{}:{}:{}",
            invitation.accept_as,
            invitation.inviter.plain(),
            invitation.guild.plain()
        ),
        label: "Accept",
        danger: false,
        emoji: None,
        disabled: false,
    };
    let card = Card {
        buttons: vec![button],
        ..Card::titled("Invitation", &text, YELLOW)
    };
    Action::alert(AlertKind::Invitation, card)
}

// The officer that the guild notification of a guild command names instead of the bridge
// account.
pub(in crate::bridge) struct Credit {
    pub(in crate::bridge) label: String,
    pub(in crate::bridge) kick: Option<Kick>,
}

#[derive(Default)]
pub struct Moderation {
    // Kicks that wait for the officer's confirmation, by the slash command's ID.
    pub(in crate::bridge) confirmations: HashMap<NonZeroU64, (OfficerAction, Instant)>,
    // Requests that wait for a second officer, by the ID of the asking interaction, with
    // their end and their post.
    pub(in crate::bridge) approvals: HashMap<NonZeroU64, Waiting>,
    // Requests from before a restart, which the start ends.
    pub(in crate::bridge) kept_approvals: Vec<PendingApproval>,
    // Actions that wait for the player directory to give the player's UUID.
    pub(in crate::bridge) finding: crate::bridge::directory::Waiting<(Box<OfficerAction>, Reply)>,
}

pub(in crate::bridge) type Waiting = (OfficerAction, Instant, Option<MessageRef>);

impl Moderation {
    pub(in crate::bridge) fn new(kept_approvals: Vec<PendingApproval>) -> Self {
        Self {
            kept_approvals,
            ..Self::default()
        }
    }
}

impl Core {
    pub(in crate::bridge) fn start_moderation(
        &mut self,
        command: ModerationCommand,
        now: Instant,
    ) -> Vec<Action> {
        let ModerationCommand {
            definition,
            arguments,
            asker,
            reply,
        } = command;
        let (officer, reply) = match self.pass_level(definition, asker, &arguments, reply, None) {
            Ok(passed) => passed,
            Err(refused) => return refused,
        };
        let officer_id = officer.asker.id;
        let command = commands::written(definition, &arguments);
        let refuse = |core: &mut Core, reply: Reply, text: &str| {
            let answer = core.answer_officer(reply, commands::failure_card(definition.title, text));
            let audit = audit_entry(definition.title, officer_id, &command, text, RED);
            answer.into_iter().chain([Action::audit(audit)]).collect()
        };
        let guild = guild::of(definition);
        if !self.connections.minecraft() && !guild.offline {
            return refuse(self, reply, NOT_CONNECTED);
        }
        if guild.accepts_join_request
            && let Err(text) = self.bridge_account.may_accept(Accept::JoinRequest)
        {
            return refuse(self, reply, text);
        }
        let mut input = GuildInput {
            player: arguments.first().cloned().unwrap_or_default(),
            second: arguments.get(1).cloned().unwrap_or_default(),
            filtered_words: self.settings.filtered_words(),
            account: self.bridge_account.name().map(OutsideText::plain),
            guild: self.shown_guild.name().map(OutsideText::plain),
        };
        let line = match (guild.line)(&mut input) {
            Ok(line) => line,
            Err(error) => return refuse(self, reply, error.text()),
        };
        let (player, second) = (input.player, input.second);
        let question = guild.question.map(|question| question(&player, &second));
        let work = match guild.invites {
            true => Work::Invite {
                line: Ok(line),
                rank: None,
            },
            false => Work::InGame(Ok(line)),
        };
        // Hypixel holds an admin to the bridge account's rank, and a mute of everyone acts on
        // guild chat, not on a member.
        let everyone = guild.everyone && player.eq_ignore_ascii_case("everyone");
        let unchecked =
            guild.rank == Some(RankChange::Kept) && (officer.level >= Level::Admin || everyone);
        let lookup = match guild.player_check {
            Some(_) if !unchecked => Lookup::NotLookedUp,
            _ => Lookup::NotNeeded(self.uuid_of(&player)),
        };
        let rank = guild
            .rank
            .as_ref()
            .filter(|_| !unchecked)
            .map(|change| RankAsked {
                change,
                named: second.clone(),
            });
        let length = match guild.second {
            Second::Length => durations::parse(&second),
            _ => None,
        };
        let reason = match guild.second {
            Second::Reason => second,
            _ => String::new(),
        };
        let action = OfficerAction {
            player,
            lookup,
            reason,
            length,
            question,
            rank,
            ..self.asked(definition, &arguments, officer, work)
        };
        if guild.names_guild && action.player.is_empty() {
            let (deferred, reply) = reply.waits();
            // Hypixel's guild info starts with the guild's name, which the confirmation shows.
            self.read_in_game(GuildInfoRead::Leave(Box::new(action), reply));
            return deferred.into_iter().collect();
        }
        self.pass_gates(action, reply, now)
    }

    // The guild info read the guild's name into the shown guild, or did not answer.
    pub(in crate::bridge) fn leave_guild_named(
        &mut self,
        mut leave: Box<OfficerAction>,
        reply: Reply,
        answered: bool,
        now: Instant,
    ) -> Vec<Action> {
        let guild = (self.shown_guild.name())
            .filter(|_| answered)
            .map(|guild| guild.plain().to_string());
        let Some(guild) = guild else {
            let text = "Hypixel didn't send the guild's name. Run /leave again.";
            return self.leave_failed(&leave, reply, text);
        };
        leave.question = Some(leave_question(&guild, ""));
        leave.player = guild;
        self.pass_gates(*leave, reply, now)
    }

    pub(in crate::bridge) fn leave_failed(
        &mut self,
        leave: &OfficerAction,
        reply: Reply,
        text: &str,
    ) -> Vec<Action> {
        let card = commands::failure_card(leave.definition.title, text);
        let answer = self.answer_officer(reply, card);
        answer.into_iter().chain([leave.audit(text, RED)]).collect()
    }

    // The button is on a message that the officers share, so anyone there can press it.
    pub(in crate::bridge) fn accept_pressed(
        &mut self,
        press: Press,
        player: String,
        now: Instant,
    ) -> Vec<Action> {
        let Press {
            interaction,
            user,
            name,
            roles,
            ..
        } = press;
        let asker = Asker::command(user, name, roles);
        let refusal = "Only officers can accept join requests.";
        let misplaced = self.bridge_account.may_accept(Accept::JoinRequest).err();
        let refusals = (refusal, misplaced);
        let player = (player, None);
        self.accept(&ACCEPT, asker, interaction, player, refusals, now)
    }

    // The invitation is in the log channel, which officers may read too.
    pub(in crate::bridge) fn invitation_pressed(
        &mut self,
        press: Press,
        button: String,
        now: Instant,
    ) -> Vec<Action> {
        let mut parts = button.splitn(3, ':');
        let invitation = Invitation {
            accept_as: parts.next().unwrap_or_default().into(),
            inviter: parts.next().unwrap_or_default().into(),
            guild: parts.next().unwrap_or_default().into(),
        };
        let Press {
            interaction,
            user,
            name,
            roles,
            manager,
            ..
        } = press;
        let asker = Asker {
            id: user,
            name,
            roles,
            via: Via::Panel { manager },
        };
        let refusal = "Only admins can accept an invitation.";
        // An Accept from before a join or a restart must not take a join request instead.
        let misplaced = self.bridge_account.may_accept(Accept::Invitation).err();
        let definition = &INVITATION;
        let refusals = (refusal, misplaced);
        let player = (invitation.accept_as.clone(), Some(invitation));
        self.accept(definition, asker, interaction, player, refusals, now)
    }

    fn accept(
        &mut self,
        definition: &'static Definition,
        asker: Asker,
        interaction: Interaction,
        (player, invitation): (String, Option<Invitation>),
        (refusal, misplaced): (&str, Option<&str>),
        now: Instant,
    ) -> Vec<Action> {
        let user = asker.id;
        let command = commands::written(definition, std::slice::from_ref(&player));
        let refuse = |text: &str| {
            vec![
                Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::PrivateCard(commands::failure_card(definition.title, text)),
                },
                Action::audit(audit_entry(definition.title, user, &command, text, RED)),
            ]
        };
        let arguments = [player.clone()];
        let reply = Reply::New(interaction.clone());
        let officer = match self.pass_level(definition, asker, &arguments, reply, Some(refusal)) {
            Ok((officer, _)) => officer,
            Err(refused) => return refused,
        };
        let Ok(line) = self.guild_line(definition, &player, "") else {
            return vec![];
        };
        if !self.connections.minecraft() {
            return refuse(NOT_CONNECTED);
        }
        if let Some(text) = misplaced {
            return refuse(text);
        }
        let work = Work::InGame(Ok(line));
        let action = OfficerAction {
            invitation,
            ..self.asked(definition, &arguments, officer, work)
        };
        // The card is in Discord's layout components, so the officer
        // gets the reply on their own.
        self.pass_gates(action, Reply::New(interaction), now)
    }

    // The game line of a guild command that the bridge runs on its own, or builds again after a
    // wait.
    pub(in crate::bridge) fn guild_line(
        &self,
        definition: &Definition,
        player: &str,
        second: &str,
    ) -> Result<GameLine, LineError> {
        let mut input = GuildInput {
            player: player.into(),
            second: second.into(),
            filtered_words: self.settings.filtered_words(),
            account: None,
            guild: None,
        };
        (guild::of(definition).line)(&mut input)
    }
}

// The bridge account carried out the action, so the notice names the officer instead.
// Promotions and demotions name no one, so the officer goes at the end.
pub fn credit(text: &str, bridge_account: Option<&str>, officer: &str) -> String {
    let found = bridge_account.and_then(|account| Some((text.find(account)?, account.len())));
    let Some((start, length)) = found else {
        return format!("{text} by {officer}");
    };
    // The rank in brackets before the name goes with it.
    let rank_start = text[..start]
        .strip_suffix(' ')
        .and_then(|before| before.strip_suffix(']'))
        .and_then(|before| before.rfind('['))
        .unwrap_or(start);
    format!(
        "{}{officer}{}",
        &text[..rank_start],
        &text[start + length..]
    )
}
