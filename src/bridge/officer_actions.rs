use std::num::NonZeroU64;
use std::time::{Duration, SystemTime};

use super::chat_line::Invitation;
use super::commands::approvals::Approval;
use super::commands::moderation::Credit;
use super::commands::{self, Definition, Level, guild};
use super::limits::DailyLimit;
use super::panel::PanelInput;
use super::rank_limits::RankAsked;
use super::runner::{Outcome, Reader};
use super::{Action, Card, Interaction, Kick, MessageRef, PlayerUuid, Rank, Response};

// An officer's guild command or ban, from any entry. It passes its gates in a fixed order: the
// level, the daily limit, the player's UUID for an invite, a ban, a rank change, or an officer's
// kick or mute, the rank limit, the name check, the approval request, the count, and the run. A
// gate that it passed leaves its mark in the data, so a wait comes back to `pass_gates` and goes
// on at the next gate.
pub(super) struct OfficerAction {
    pub(super) definition: &'static Definition,
    pub(super) officer: Officer,
    // As the officer wrote it, for the audit entry, with the player as the player directory
    // spells them once found.
    pub(super) command: String,
    // As the officer wrote it, until the player directory gives its spelling.
    pub(super) player: String,
    pub(super) lookup: Lookup,
    // Empty for an action other than a kick or a ban.
    pub(super) reason: String,
    // The length of a mute.
    pub(super) length: Option<Duration>,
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
    // The invitation that an Accept button accepts, which the audit entry names instead of the
    // player in Hypixel's hint.
    pub(super) invitation: Option<Invitation>,
}

pub(super) enum Work {
    // A guild command's game line.
    InGame(String),
    // A guild invite's game line, and the rank that the player gets on joining.
    Invite { line: String, rank: Option<Rank> },
    // A ban for its length, or without an end.
    Ban { length: Option<Duration> },
}

// The player's UUID, which an invite, a ban, a rank change, and an officer's kick or mute check
// the player by.
pub(super) enum Lookup {
    // An admin's kick or mute, or a mute of everyone, runs by name, and Hypixel answers for an
    // unknown name. The UUID if the player directory knew the name at an approval request, for
    // the head on the DMs about it.
    NotNeeded(Option<PlayerUuid>),
    NotLookedUp,
    Found(PlayerUuid),
    // The player directory could not reach Mojang. Only an invite gets this far, and it goes
    // out without its checks, because an outage must not stop officers from inviting.
    Unavailable,
}

// The member who asks for an action, as the entry hands them to the first gate.
#[derive(Clone)]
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
    // A guild page of the panel, or the Accept button of an invitation, where Discord's Manage
    // Server permission counts as admin, as on /config.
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

// The officer or admin who asks for an action, at their level when they ask. Their roles'
// rank ceilings count for a rank that they give.
#[derive(Clone)]
pub(super) struct Officer {
    pub(super) asker: Asker,
    pub(super) level: Level,
}

// Where the officer hears how one pass through the gates ended.
#[derive(Clone)]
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
    // A button or form of the member card on a panel, whose answer shows on the card.
    Card {
        interaction: Interaction,
        panel: NonZeroU64,
        // An answer that comes after another pick on the panel stays off the new card.
        card: NonZeroU64,
    },
}

impl Reply {
    pub(super) fn interaction(&self) -> Option<&Interaction> {
        match self {
            Reply::New(interaction)
            | Reply::NameCheck(interaction)
            | Reply::Approved(interaction)
            | Reply::Deferred(interaction)
            | Reply::Card { interaction, .. } => Some(interaction),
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
            Reply::Card {
                panel,
                card: opened,
                ..
            } => Some(Action::ShowOnCard {
                panel,
                card: opened,
                answer: card,
            }),
        }
    }
}

impl OfficerAction {
    pub(super) fn new(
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
            lookup: Lookup::NotNeeded(None),
            reason: String::new(),
            length: None,
            limit: None,
            approval: Approval::NotNeeded,
            question: None,
            rank: None,
            work,
            reply: None,
            invitation: None,
        }
    }

    // A kick that belongs to another action, the purge or a ban, so it counts against no limit.
    pub(super) fn kick(
        player: &str,
        uuid: PlayerUuid,
        reason: &str,
        line: String,
        officer: Officer,
    ) -> Self {
        let arguments = [player.to_string(), reason.to_string()];
        Self {
            reason: reason.into(),
            lookup: Lookup::NotNeeded(Some(uuid)),
            ..Self::new(&guild::KICK, &arguments, officer, Work::InGame(line))
        }
    }

    // The command starts with the player as the first argument.
    pub(super) fn spell_player(&mut self, name: String) {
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
            label: format!("{} (Discord)", self.officer.asker.name),
            kick: (self.definition.name == guild::KICK.name).then(|| Kick::Discord {
                officer: self.officer.asker.id,
                reason: self.reason.clone(),
            }),
        })
    }

    pub(super) fn answered(self, outcome: Outcome, at: SystemTime) -> Vec<Action> {
        let (reply, color) = outcome.reply();
        let audit = self.entry(&reply, color, Some(at));
        let card = Card::titled(self.definition.title, &reply, color);
        let answer = self.reply.and_then(|to| to.answer(card));
        answer.into_iter().chain([audit]).collect()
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
