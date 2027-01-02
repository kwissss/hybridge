use std::time::Instant;

use super::cards::RED;
use super::commands::approvals::Approval;
use super::commands::guild::LineError;
use super::commands::{self, Definition, Level, audit_entry, failure_card, guild};
use super::directory::{Missing, Player, Unknown};
use super::discord_text::OutsideText;
use super::in_game::GameLine;
use super::officer_actions::{Asker, Lookup, Officer, OfficerAction, Via, Work};
use super::officer_replies::Reply;
use super::shown_name::ShownName;
use super::{Action, Core};

impl Core {
    // The first gate, the only place that works out an action's level. The action keeps the
    // level across every wait. An entry may give its own refusal, which goes under the
    // command's title.
    pub(super) fn pass_level(
        &mut self,
        definition: &Definition,
        asker: Asker,
        arguments: &[String],
        reply: Reply,
        refusal: Option<&str>,
    ) -> Result<(Officer, Reply), Vec<Action>> {
        let level = match asker.via {
            Via::Panel { manager: true } => Level::Admin,
            Via::Command | Via::Panel { manager: false } => {
                self.level_for(asker.id, &asker.roles, definition)
            }
        };
        if level < definition.level {
            let (card, text) = match refusal {
                Some(text) => (failure_card(definition.title, text), text.to_string()),
                None => (
                    self.level_refusal(asker.id, &asker.roles, definition),
                    self.level_text(asker.id, &asker.roles, definition),
                ),
            };
            let answer = self.answer_officer(reply, card);
            let command = commands::written(definition, arguments);
            let command = OutsideText::from(command).to_string();
            let audit = audit_entry(definition.title, asker.id, &command, &text, RED);
            return Err(answer.into_iter().chain([Action::audit(audit)]).collect());
        }
        Ok((Officer { asker, level }, reply))
    }

    // An action that an officer or admin asked for, with the daily limit and the approval of
    // their level.
    pub(super) fn asked(
        &self,
        definition: &'static Definition,
        arguments: &[String],
        officer: Officer,
        work: Work,
    ) -> OfficerAction {
        let level = officer.level;
        OfficerAction {
            limit: definition.limit.filter(|_| level < Level::Admin),
            approval: self.approval(definition, level),
            ..OfficerAction::new(definition, arguments, officer, work)
        }
    }

    // Each entry and each wait comes here. Other actions of the officer may run during a wait,
    // so each pass checks the limit again.
    pub(super) fn pass_gates(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        // A ban is Hybridge's own record, and its kick comes here too.
        let changes_guild =
            !matches!(action.work, Work::Ban { .. }) && guild::of(action.definition).changes_guild;
        if let Some(text) = self.guild_refusal().filter(|_| changes_guild) {
            self.left_open(&action);
            return self.refused(&action, reply, text);
        }
        let limit = action.limit;
        if let Some((text, alert)) =
            self.over_limit(action.officer.asker.id, limit, &action.command, now)
        {
            let mut actions = self.refused_over_limit(&action, reply, &text);
            actions.push(alert);
            return actions;
        }
        let (action, reply) = match self.pass_player_gate(action, reply, now) {
            Ok(passed) => passed,
            Err(actions) => return actions,
        };
        let (action, reply) = match self.pass_rank_limit(action, reply) {
            Ok(passed) => passed,
            Err(actions) => return actions,
        };
        let mut action = action;
        if let Some(question) = action.question.take() {
            return self.ask_to_confirm(action, &question, reply, now);
        }
        if action.approval == Approval::Needed {
            return self.ask_approval(action, reply, now);
        }
        let counted = self.count_use(action.officer.asker.id, action.limit, now);
        let mut actions = match &action.work {
            Work::InGame(line) | Work::Invite { line, .. } => {
                let line = line.clone();
                self.run_guild_command(line, action, reply, now)
            }
            Work::Ban { .. } => self.run_ban(action, reply, now),
            Work::RemoveSavedLogin => self.remove_saved_login(action, reply),
        };
        actions.extend(counted);
        actions
    }

    // The player's check runs on each pass, because the player may join, leave, or be banned
    // during a wait.
    fn pass_player_gate(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Result<(OfficerAction, Reply), Vec<Action>> {
        let player = match &action.lookup {
            Lookup::NotNeeded(_) | Lookup::Unavailable => return Ok((action, reply)),
            Lookup::Found(uuid) => Player {
                uuid: *uuid,
                name: ShownName::new(&action.player),
            },
            Lookup::NotLookedUp => {
                let name = action.player.clone();
                // A known name answers at once, so only a wait for Mojang needs the deferral.
                let (deferred, reply) = match self.known_player(&name) {
                    Some(_) => (None, reply),
                    None => reply.waits(),
                };
                let waiting = (Box::new(action), reply);
                self.moderation.finding.push(&name, waiting);
                let found = self.find_uuid(&name, now);
                return Err(deferred.into_iter().chain(found).collect());
            }
        };
        let checked = match action.work {
            Work::Ban { .. } => self.ban_check(&player),
            _ => {
                let check = guild::of(action.definition).player_check;
                let check = check.expect("only a command with a player check looks the player up");
                check(self, &player)
            }
        };
        match checked {
            Ok(()) => Ok((action, reply)),
            Err(text) => Err(self.refused(&action, reply, &text)),
        }
    }

    // A ban, a rank change, and an officer's kick or mute need the UUID, while an invite goes
    // on without it when Mojang cannot answer.
    pub(super) fn officer_player_found(
        &mut self,
        mut action: OfficerAction,
        reply: Reply,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        match found {
            Ok(Player { uuid, name }) => {
                action.spell_player(name.plain().into());
                action.lookup = Lookup::Found(uuid);
                if let Work::InGame(line) | Work::Invite { line, .. } = &mut action.work {
                    let second = action.rank.as_ref().map_or("", |asked| &asked.named);
                    match self.guild_line(action.definition, name.plain(), Some(uuid), second) {
                        Ok(found) => *line = Ok(found),
                        // The filtered words can change during the wait.
                        Err(error) => return self.refused(&action, reply, error.text()),
                    }
                }
            }
            Err(Unknown {
                missing: Missing::Unavailable,
                ..
            }) if matches!(action.work, Work::Invite { .. }) => {
                action.lookup = Lookup::Unavailable;
            }
            Err(unknown) => return self.refused(&action, reply, &unknown.text().to_string()),
        }
        self.pass_gates(action, reply, now)
    }

    fn run_guild_command(
        &mut self,
        line: Result<GameLine, LineError>,
        mut action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let (running, reply) = reply.runs_in_game(&action);
        let of_purge = matches!(reply, Reply::Purge);
        action.reply = Some(reply);
        let failed = match line {
            Ok(line) if of_purge => {
                let queued = self.run_in_game(line, action);
                self.purge_kick_queued(queued);
                vec![]
            }
            line => self.run_or_fail(line, action, now),
        };
        running.into_iter().chain(failed).collect()
    }

    fn refused_over_limit(
        &mut self,
        action: &OfficerAction,
        reply: Reply,
        text: &str,
    ) -> Vec<Action> {
        let title = action.definition.title;
        // The second officer did not ask, so the answer names the officer who did.
        let answered = if reply.to_approver() {
            format!("<@{}> reached their daily limit.", action.officer.asker.id)
        } else {
            text.to_string()
        };
        let answer = self.answer_officer(reply, failure_card(title, &answered));
        // The action did not run, so the audit entry names no second officer.
        let command = action.command.to_string();
        let audit = audit_entry(title, action.officer.asker.id, &command, text, RED);
        answer.into_iter().chain([Action::audit(audit)]).collect()
    }
}
