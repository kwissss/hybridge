use std::time::Instant;

use super::cards::{RED, YELLOW};
use super::commands::approvals::Approval;
use super::commands::run::level_text;
use super::commands::{self, Definition, Level, audit_entry, failure_card, guild};
use super::directory::{Missing, Player, Unknown};
use super::limits::DailyLimit;
use super::officer_actions::{Asker, Lookup, Officer, OfficerAction, Reply, Via, Work};
use super::rank_limits::refused;
use super::runner::Owner;
use super::{Action, Card, Core, Interaction, Response};

impl Core {
    // The first gate, the only place that works out an action's level. The action keeps the
    // level across every wait. An entry may give its own refusal, which goes under the
    // command's title.
    pub(super) fn pass_level(
        &self,
        definition: &Definition,
        asker: Asker,
        arguments: &[String],
        reply: Reply,
        refusal: Option<&str>,
    ) -> Result<(Officer, Reply), Vec<Action>> {
        let level = match asker.via {
            Via::Command => self.level_for(&asker.roles, definition),
            Via::Panel { manager: true } => Level::Admin,
            Via::Panel { manager: false } => self.level_of(&asker.roles),
        };
        if level < definition.level {
            let (title, text) = match refusal {
                Some(text) => (definition.title, text.to_string()),
                None => ("Not allowed", level_text(definition)),
            };
            let answer = reply.answer(failure_card(title, &text));
            let command = commands::written(definition, arguments);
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
        // A known UUID shows the player's head on the audit entry.
        let uuid = arguments.first().and_then(|player| self.uuid_of(player));
        OfficerAction {
            limit: DailyLimit::of(definition).filter(|_| level < Level::Admin),
            approval: self.approval(definition, level),
            lookup: Lookup::NotNeeded(uuid),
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
        let limit = action.limit;
        if let Some((text, alert)) =
            self.over_limit(action.officer.asker.id, limit, &action.command, now)
        {
            let mut actions = over_limit(&action, reply, &text);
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
        let mut actions = match action.work {
            Work::InGame(_) | Work::Invite { .. } => self.run_guild_command(action, reply),
            Work::Ban { .. } => self.run_ban(action, reply, now),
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
                name: action.player.clone(),
            },
            Lookup::NotLookedUp => {
                let name = action.player.clone();
                // A known name answers at once, so only a wait for Mojang needs the deferral.
                let (deferred, reply) = match self.known_player(&name) {
                    Some(_) => (None, reply),
                    None => reply.deferred(),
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
            Err(text) => Err(refused(&action, reply, &text)),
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
                if let Work::InGame(line) | Work::Invite { line, .. } = &mut action.work {
                    let second = action.rank.as_ref().map_or("", |asked| &asked.named);
                    *line = self.guild_line(action.definition, &name, second);
                }
                action.spell_player(name);
                action.lookup = Lookup::Found(uuid);
            }
            Err(Unknown {
                missing: Missing::Unavailable,
                ..
            }) if matches!(action.work, Work::Invite { .. }) => {
                action.lookup = Lookup::Unavailable;
            }
            Err(unknown) => return refused(&action, reply, &unknown.text()),
        }
        self.pass_gates(action, reply, now)
    }

    fn run_guild_command(&mut self, mut action: OfficerAction, reply: Reply) -> Vec<Action> {
        let title = action.definition.title;
        let update = |interaction: &Interaction, text: &str| Action::Respond {
            interaction: interaction.clone(),
            response: Response::UpdateCard(Card::titled(title, text, YELLOW)),
        };
        let answer = match &reply {
            Reply::New(interaction) => Some(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred { ephemeral: true },
            }),
            Reply::NameCheck(interaction) => {
                let check = guild::of(action.definition)
                    .name_check
                    .as_ref()
                    .expect("only commands with a name check ask first");
                let text = format!("{} **{}**…", check.doing, action.player);
                Some(update(interaction, &text))
            }
            Reply::Approved(interaction) => Some(update(interaction, &action.running())),
            Reply::Deferred(_) | Reply::Message(_) | Reply::Purge | Reply::Card { .. } => None,
        };
        action.reply = match reply {
            Reply::New(interaction)
            | Reply::NameCheck(interaction)
            | Reply::Approved(interaction)
            | Reply::Deferred(interaction) => Some(Reply::Deferred(interaction)),
            Reply::Message(origin) => Some(Reply::Message(origin)),
            Reply::Purge => None,
            card @ Reply::Card { .. } => Some(card),
        };
        let (Work::InGame(line) | Work::Invite { line, .. }) = &action.work else {
            unreachable!("only a guild command runs in the game")
        };
        let (line, reader) = (line.clone(), action.reader());
        let owner = match action.reply {
            None => Owner::Purge(action),
            Some(_) => Owner::Officer(action),
        };
        self.run_in_game(line, reader, owner);
        answer.into_iter().collect()
    }
}

fn over_limit(action: &OfficerAction, reply: Reply, text: &str) -> Vec<Action> {
    let title = action.definition.title;
    let answer = match reply {
        // The second officer did not ask, so the answer names the officer who did.
        Reply::Approved(_) => {
            let text = format!("<@{}> reached their daily limit.", action.officer.asker.id);
            reply.answer(failure_card(title, &text))
        }
        _ => reply.answer(failure_card(title, text)),
    };
    // The action did not run, so the audit entry names no second officer.
    let audit = audit_entry(title, action.officer.asker.id, &action.command, text, RED);
    answer.into_iter().chain([Action::audit(audit)]).collect()
}
