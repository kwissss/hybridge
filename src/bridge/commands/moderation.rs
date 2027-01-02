use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::accept::ACCEPT;
use super::approvals::PendingApproval;
use super::guild::{self, GuildInput, LineError, RankChange, Second};
use super::leave::leave_question;
use crate::bridge::bridge_account::Accept;
use crate::bridge::cards::RED;
use crate::bridge::chat_line::Invitation;
use crate::bridge::commands::{self, Definition, Level, ModerationCommand, audit_entry};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::directory::Player;
use crate::bridge::discord_text::OutsideText;
use crate::bridge::guild_info::GuildInfoRead;
use crate::bridge::in_game::GameLine;
use crate::bridge::mentions::{NamedCommand, mention, mentioned_in, unlinked, unlinked_by_name};
use crate::bridge::officer_actions::{Asker, Lookup, Officer, OfficerAction, Work};
use crate::bridge::officer_replies::Reply;
use crate::bridge::rank_limits::RankAsked;
use crate::bridge::typed_uuids::{UuidCommand, typed_uuid};
use crate::bridge::{
    Action, Core, Interaction, Kick, MessageRef, PlayerUuid, Press, Response, durations,
};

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
    // Commands with a typed UUID that wait for the player's name.
    pub(in crate::bridge) naming: Vec<(PlayerUuid, UuidCommand)>,
}

// A command whose officer passed the level.
pub(in crate::bridge) struct PassedCommand {
    pub(in crate::bridge) definition: &'static Definition,
    pub(in crate::bridge) arguments: Vec<String>,
    pub(in crate::bridge) officer: Officer,
    pub(in crate::bridge) reply: Reply,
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
            player,
            asker,
            reply,
            names,
        } = command;
        let (officer, reply) = match self.pass_level(definition, asker, &arguments, reply, None) {
            Ok(passed) => passed,
            Err(refused) => return refused,
        };
        let command = PassedCommand {
            definition,
            arguments,
            officer,
            reply,
        };
        if let Some(uuid) = typed_uuid(definition, &command.arguments) {
            return match self.player_with(uuid) {
                Some(player) => self.run_with_name(command, player, now),
                None => self.wait_for_name(uuid, UuidCommand::Guild(command), now),
            };
        }
        let Some(member) = mentioned_in(definition, &command.arguments) else {
            return self.run_moderation(command, player, now);
        };
        if let Err(text) = self.may_run(definition) {
            return self.refuse_moderation(command, text);
        }
        if let Some(uuid) = self.links.of_discord(member).map(|link| link.uuid) {
            return self.with_current_name(uuid, NamedCommand::Officer(Box::new(command)), now);
        }
        let text = match names {
            Some(names) => {
                let text = unlinked_by_name(member, &names, self.settings.filtered_words());
                OutsideText::from(text).to_string()
            }
            None => unlinked(&format!("<@{member}>")),
        };
        self.refuse_moderation(command, &text)
    }

    // The player whom the command mentions, by the name that they have now, or Err with the text when
    // nobody knows it.
    pub(in crate::bridge) fn mentioned_named(
        &mut self,
        command: PassedCommand,
        player: Result<Player, String>,
        now: Instant,
    ) -> Vec<Action> {
        match player {
            Ok(player) => self.run_with_name(command, player, now),
            Err(text) => self.refuse_moderation(command, &text),
        }
    }

    // The name takes the place of the mention or the UUID, also in the audit entry.
    pub(in crate::bridge) fn run_with_name(
        &mut self,
        mut command: PassedCommand,
        player: Player,
        now: Instant,
    ) -> Vec<Action> {
        command.arguments[0] = player.name.plain().into();
        self.run_moderation(command, Some(player.uuid), now)
    }

    pub(in crate::bridge) fn refuse_moderation(
        &mut self,
        command: PassedCommand,
        text: &str,
    ) -> Vec<Action> {
        let title = command.definition.title;
        let escaped = |text: &str| OutsideText::from(text).to_string();
        let mut written = escaped(&commands::written(command.definition, &command.arguments));
        // Discord shows an escaped mention as an ID, not as the name of the member.
        if let Some(first) = command.arguments.first()
            && let Some(member) = mention(first)
        {
            written = written.replacen(&escaped(first), &format!("<@{member}>"), 1);
        }
        let audit = audit_entry(title, command.officer.asker.id, &written, text, RED);
        let answer = self.answer_officer(command.reply, commands::failure_card(title, text));
        answer.into_iter().chain([Action::audit(audit)]).collect()
    }

    fn may_run(&self, definition: &Definition) -> Result<(), &'static str> {
        let guild = guild::of(definition);
        if !self.connections.minecraft() && !guild.offline {
            return Err(NOT_CONNECTED);
        }
        if guild.accepts_join_request {
            self.bridge_account.may_accept(Accept::JoinRequest)?;
        }
        Ok(())
    }

    fn run_moderation(
        &mut self,
        command: PassedCommand,
        known: Option<PlayerUuid>,
        now: Instant,
    ) -> Vec<Action> {
        let definition = command.definition;
        let guild = guild::of(definition);
        if let Err(text) = self.may_run(definition) {
            return self.refuse_moderation(command, text);
        }
        if guild.logs_out && self.bridge_account.may_remove_saved_login() {
            return self.ask_to_remove_saved_login(command, now);
        }
        let arguments = &command.arguments;
        let player = arguments.first().cloned().unwrap_or_default();
        // The word means the whole guild chat, also when a player has that name.
        let everyone = guild.everyone && known.is_none() && player.eq_ignore_ascii_case("everyone");
        let uuid = match everyone {
            true => None,
            false => known.or_else(|| self.uuid_of(&player)),
        };
        let mut input = GuildInput {
            player,
            uuid,
            second: arguments.get(1).cloned().unwrap_or_default(),
            filtered_words: self.settings.filtered_words(),
            account: self.bridge_account.name().map(OutsideText::plain),
            guild: self.shown_guild.name().map(OutsideText::plain),
        };
        let line = match (guild.line)(&mut input) {
            Ok(line) => line,
            Err(error) => return self.refuse_moderation(command, error.text()),
        };
        let PassedCommand {
            arguments,
            officer,
            reply,
            ..
        } = command;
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
        let unchecked =
            guild.rank == Some(RankChange::Kept) && (officer.level >= Level::Admin || everyone);
        let lookup = match guild.player_check {
            Some(_) if !unchecked => known.map_or(Lookup::NotLookedUp, Lookup::Found),
            _ => Lookup::NotNeeded(uuid),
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
        if let Some(denied) = self.accept_on_denied(&press, &player) {
            return denied;
        }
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

    pub(super) fn accept(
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
        let command = OutsideText::from(command).to_string();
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
        // An invitation keeps the name that Hypixel wrote.
        let uuid = match &invitation {
            Some(_) => None,
            None => self.uuid_of(&player),
        };
        let Ok(line) = self.guild_line(definition, &player, uuid, "") else {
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
            lookup: Lookup::NotNeeded(uuid),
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
        uuid: Option<PlayerUuid>,
        second: &str,
    ) -> Result<GameLine, LineError> {
        let mut input = GuildInput {
            player: player.into(),
            uuid,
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
