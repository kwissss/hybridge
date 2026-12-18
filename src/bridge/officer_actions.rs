use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::cards::{RED, YELLOW};
use super::commands::approvals::Approval;
use super::commands::moderation::Credit;
use super::commands::run::level_text;
use super::commands::{self, Definition, Level, audit_entry, audit_facts, failure_card, guild};
use super::directory::{Missing, Player, Unknown};
use super::limits::DailyLimit;
use super::panel::PanelInput;
use super::rank_limits::{RankAsked, refused};
use super::runner::{Outcome, Owner, Reader};
use super::{Action, Card, Core, Interaction, Kick, MessageRef, PlayerUuid, Response};

// An officer's guild command or ban, from any entry. It passes its gates in a fixed order: the
// level, the daily limit, the player's UUID for an invite, a ban, or a rank change, the rank
// limit, the name check, the approval request, the count, and the run. A gate that it passed
// leaves its mark in the data, so a wait comes back to `pass_gates` and goes on at the next gate.
pub(super) struct OfficerAction {
    pub(super) definition: &'static Definition,
    pub(super) officer: Officer,
    // As the officer wrote it, for the audit entry, with the player as the player directory
    // spells them once found.
    pub(super) command: String,
    // As the officer wrote it, until the player directory gives its spelling.
    pub(super) player: String,
    // For the head on the DMs about an approval request: the player's UUID if the player
    // directory knew the name at the request.
    pub(super) head: Option<PlayerUuid>,
    pub(super) lookup: Lookup,
    // Empty for an action other than a kick or a ban.
    pub(super) reason: String,
    // The daily limit that the officer uses up when the action runs. None for an admin, for an
    // action without a limit, and for an action that belongs to another, such as the kick
    // after a ban.
    pub(super) limit: Option<DailyLimit>,
    pub(super) approval: Approval,
    // Asked before the name check, until the officer passes it.
    pub(super) question: Option<String>,
    // Checked against the officer's rank limit, until the officer passes it.
    pub(super) rank: Option<RankAsked>,
    pub(super) work: Work,
    // Where the outcome in the game goes, once the action runs.
    pub(super) reply: Option<Reply>,
}

pub(super) enum Work {
    // A guild command's game line.
    InGame(String),
    // A guild invite's game line, and the rank that the player gets on joining.
    Invite { line: String, rank: Option<String> },
    // A ban for its length, or without an end.
    Ban { length: Option<Duration> },
}

// The player's UUID, which an invite, a ban, and a rank change check the player by.
pub(super) enum Lookup {
    // A kick or a mute runs by name, and Hypixel answers for an unknown name.
    NotNeeded,
    NotLookedUp,
    Found(PlayerUuid),
    // The player directory could not reach Mojang. Only an invite gets this far, and it goes
    // out without its checks, because an outage must not stop officers from inviting.
    Unavailable,
}

// The member who asks for an action, as the entry hands them to the first gate.
pub(crate) struct Asker {
    pub(super) id: NonZeroU64,
    pub(super) name: String,
    pub(super) roles: Vec<NonZeroU64>,
    pub(super) via: Via,
}

// The kind of entry, which decides what counts for the level besides the admin and officer
// roles.
#[derive(Clone, Copy)]
pub(super) enum Via {
    // A slash command, a command with the prefix, or a card button that runs one, where a
    // role's command permission counts.
    Command,
    // A guild page of the panel, where Discord's Manage Server permission counts as admin.
    Panel { manager: bool },
}

impl Asker {
    pub(super) fn command(id: NonZeroU64, name: String, roles: Vec<NonZeroU64>) -> Self {
        Self {
            id,
            name,
            roles,
            via: Via::Command,
        }
    }

    pub(super) fn on_panel(input: &PanelInput) -> Self {
        Self {
            id: input.user,
            name: input.name.clone(),
            roles: input.roles.clone(),
            via: Via::Panel {
                manager: input.manager,
            },
        }
    }
}

// The officer or admin who asks for an action, at their level when they ask.
#[derive(Clone)]
pub(super) struct Officer {
    pub(super) id: NonZeroU64,
    pub(super) name: String,
    pub(super) level: Level,
    // The officer's Discord roles, whose rank ceilings count for a rank that they give.
    pub(super) roles: Vec<NonZeroU64>,
}

// Where the officer hears how one pass through the gates ended.
pub(super) enum Reply {
    // A slash command, a member card button or form, or the Bans page, with no answer yet.
    New(Interaction),
    // The name check form, whose answer replaces the question.
    NameCheck(Interaction),
    // A second officer's press on the approval request, whose answer replaces the request.
    Approved(Interaction),
    // A response that was deferred or already shown, which the answer edits.
    Deferred(Interaction),
    // A command with the prefix in a bridge channel, which a reply in the channel answers.
    Message(MessageRef),
    // The purge, which hears the outcome of each kick itself.
    Purge,
}

impl Reply {
    pub(super) fn interaction(&self) -> Option<&Interaction> {
        match self {
            Reply::New(interaction)
            | Reply::NameCheck(interaction)
            | Reply::Approved(interaction)
            | Reply::Deferred(interaction) => Some(interaction),
            Reply::Message(_) | Reply::Purge => None,
        }
    }

    // A new slash command waits with a deferred response, which the answer then edits.
    pub(super) fn deferred(self) -> (Option<Action>, Reply) {
        match self {
            Reply::New(interaction) => (
                Some(Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::Deferred { ephemeral: true },
                }),
                Reply::Deferred(interaction),
            ),
            other => (None, other),
        }
    }

    pub(super) fn answer(self, card: Card) -> Option<Action> {
        match self {
            Reply::New(interaction) | Reply::NameCheck(interaction) => Some(Action::Respond {
                interaction,
                response: Response::PrivateCard(card),
            }),
            Reply::Approved(interaction) => Some(Action::Respond {
                interaction,
                response: Response::UpdateCard(card),
            }),
            Reply::Deferred(interaction) => Some(Action::EditResponse {
                token: interaction.token,
                card,
            }),
            Reply::Message(origin) => Some(origin.reply(card)),
            Reply::Purge => None,
        }
    }
}

impl OfficerAction {
    fn new(
        definition: &'static Definition,
        arguments: &[String],
        officer: Officer,
        work: Work,
    ) -> Self {
        Self {
            definition,
            officer,
            command: commands::written(definition, arguments),
            player: arguments.first().cloned().unwrap_or_default(),
            head: None,
            lookup: Lookup::NotNeeded,
            reason: String::new(),
            limit: None,
            approval: Approval::NotNeeded,
            question: None,
            rank: None,
            work,
            reply: None,
        }
    }

    // A kick that belongs to another action, the purge or a ban, so it counts against no limit.
    pub(super) fn kick(player: &str, reason: &str, line: String, officer: Officer) -> Self {
        let arguments = [player.to_string(), reason.to_string()];
        Self {
            reason: reason.into(),
            ..Self::new(&guild::KICK, &arguments, officer, Work::InGame(line))
        }
    }

    // The command starts with the player as the first argument.
    fn spell_player(&mut self, name: String) {
        let typed = format!("/{} {}", self.definition.name, self.player);
        if let Some(rest) = self.command.strip_prefix(&typed) {
            self.command = format!("/{} {name}{rest}", self.definition.name);
        }
        self.player = name;
    }

    pub(super) fn reader(&self) -> Reader {
        Reader::reply(self.definition, &self.player)
    }

    pub(super) fn credit(&self) -> Option<Credit> {
        guild::of(self.definition).credit.then(|| Credit {
            label: format!("{} (Discord)", self.officer.name),
            kick: (self.definition.name == guild::KICK.name).then(|| Kick::Discord {
                officer: self.officer.id,
                reason: self.reason.clone(),
            }),
        })
    }

    pub(super) fn answered(self, outcome: Outcome) -> Vec<Action> {
        let (reply, color) = outcome.reply();
        let audit = self.audit(&reply, color);
        let card = Card::titled(self.definition.title, &reply, color);
        let answer = self.reply.and_then(|to| to.answer(card));
        answer.into_iter().chain([audit]).collect()
    }

    pub(super) fn audit(&self, reply: &str, color: u32) -> Action {
        let title = self.definition.title;
        let mut facts = audit_facts(self.officer.id, &self.command, reply);
        if let Work::Invite {
            rank: Some(rank), ..
        } = &self.work
        {
            facts.push(("Rank".into(), rank.clone()));
        }
        if let Approval::By(approver) = self.approval {
            facts.push(("Approved by".into(), format!("<@{approver}>")));
        }
        Action::audit(Card::titled(title, "", color).with_facts(facts))
    }

    // What the second officer sees once their approval starts the action.
    pub(super) fn running(&self) -> String {
        let approver = match self.approval {
            Approval::By(approver) => format!("<@{approver}>"),
            _ => String::new(),
        };
        format!("{approver} approved it. Running {}…", self.command)
    }
}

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
        let officer = Officer {
            id: asker.id,
            name: asker.name,
            level,
            roles: asker.roles,
        };
        Ok((officer, reply))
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
            limit: DailyLimit::of(definition).filter(|_| level < Level::Admin),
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
        let limit = action.limit;
        if let Some((text, alert)) = self.over_limit(action.officer.id, limit, &action.command, now)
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
        let counted = self.count_use(action.officer.id, action.limit, now);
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
            Lookup::NotNeeded | Lookup::Unavailable => return Ok((action, reply)),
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

    // A ban and a rank change need the UUID, while an invite goes on without it when Mojang
    // cannot answer.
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
            Reply::Deferred(_) | Reply::Message(_) | Reply::Purge => None,
        };
        action.reply = match reply {
            Reply::New(interaction)
            | Reply::NameCheck(interaction)
            | Reply::Approved(interaction)
            | Reply::Deferred(interaction) => Some(Reply::Deferred(interaction)),
            Reply::Message(origin) => Some(Reply::Message(origin)),
            Reply::Purge => None,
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
            let text = format!("<@{}> reached their daily limit.", action.officer.id);
            reply.answer(failure_card(title, &text))
        }
        _ => reply.answer(failure_card(title, text)),
    };
    // The action did not run, so the audit entry names no second officer.
    let audit = audit_entry(title, action.officer.id, &action.command, text, RED);
    answer.into_iter().chain([Action::audit(audit)]).collect()
}
