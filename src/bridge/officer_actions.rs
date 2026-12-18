use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::approvals::Approval;
use super::commands::moderation::Credit;
use super::commands::run::level_refusal;
use super::commands::{
    self, Definition, Level, audit_entry, audit_facts, failure_embed, guild, result_embed,
};
use super::embeds::{Embed, RED, YELLOW};
use super::limits::DailyLimit;
use super::rank_limits::RankAsked;
use super::runner::{Outcome, Owner, Reader};
use super::{Action, Card, Core, Interaction, Kick, MessageRef, Response};

// An officer's guild command or ban, from any entry. It passes its gates in a fixed order: the
// level, the daily limit, the rank limit, the name check, the approval request, the UUID lookup of a ban or an
// invite, the count, and the run. A gate that it passed leaves its mark in the data, so a wait
// comes back to `pass_gates` and goes on at the next gate.
pub(super) struct OfficerAction {
    pub(super) definition: &'static Definition,
    pub(super) officer: Officer,
    // As the officer wrote it, for the audit entry.
    pub(super) command: String,
    pub(super) player: String,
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
    // A guild invite's game line, which runs once the player directory gives the UUID and the
    // player is neither a guild member nor banned, and the rank that the player gets on joining.
    Invite {
        line: String,
        invitee: Invitee,
        rank: Option<String>,
    },
    // A ban for its length, or without an end, which runs once the player directory gives the
    // UUID.
    Ban {
        length: Option<Duration>,
        uuid: Option<String>,
    },
}

pub(super) enum Invitee {
    NotLookedUp,
    Found(String),
    // The player directory could not reach Mojang. The invite goes out without the member and
    // ban checks, because an outage must not stop officers from inviting.
    Unavailable,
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

    pub(super) fn answer(self, embed: Embed) -> Option<Action> {
        match self {
            Reply::New(interaction) | Reply::NameCheck(interaction) => Some(Action::Respond {
                interaction,
                response: Response::Embed {
                    embed,
                    ephemeral: true,
                },
            }),
            Reply::Approved(interaction) => Some(Action::Respond {
                interaction,
                response: Response::Update { embed },
            }),
            Reply::Deferred(interaction) => Some(Action::EditResponse {
                token: interaction.token,
                embed,
            }),
            Reply::Message(origin) => Some(origin.reply(embed, Vec::new())),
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
        let embed = result_embed(self.definition.title, &reply, color);
        let answer = self.reply.and_then(|to| to.answer(embed));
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
        if action.officer.level < action.definition.level {
            let (definition, officer) = (action.definition, action.officer.id);
            return level_refusal(definition, officer, &action.command, reply);
        }
        let limit = action.limit;
        if let Some((text, alert)) = self.over_limit(action.officer.id, limit, &action.command, now)
        {
            let mut actions = over_limit(&action, reply, &text);
            actions.push(alert);
            return actions;
        }
        let (action, reply) = match self.pass_rank_limit(action, reply, now) {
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
        if let Work::Ban { uuid: None, .. } = action.work {
            return self.find_ban_uuid(action, reply, now);
        }
        if let Work::Invite {
            invitee: Invitee::NotLookedUp,
            ..
        } = action.work
        {
            return self.find_invite_uuid(action, reply, now);
        }
        let counted = self.count_use(action.officer.id, action.limit, now);
        let mut actions = match action.work {
            Work::InGame(_) | Work::Invite { .. } => self.run_guild_command(action, reply),
            Work::Ban { .. } => self.run_ban(action, reply, now),
        };
        actions.extend(counted);
        actions
    }

    fn run_guild_command(&mut self, mut action: OfficerAction, reply: Reply) -> Vec<Action> {
        let title = action.definition.title;
        let update = |interaction: &Interaction, text: &str| Action::Respond {
            interaction: interaction.clone(),
            response: Response::Update {
                embed: result_embed(title, text, YELLOW),
            },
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
            reply.answer(failure_embed(title, &text))
        }
        _ => reply.answer(failure_embed(title, text)),
    };
    // The action did not run, so the audit entry names no second officer.
    let audit = audit_entry(title, action.officer.id, &action.command, text, RED);
    answer.into_iter().chain([Action::audit(audit)]).collect()
}
