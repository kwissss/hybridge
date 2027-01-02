use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::chat_line::Invitation;
use super::commands::approvals::Approval;
use super::commands::guild::LineError;
use super::commands::kick::KICK;
use super::commands::moderation::Credit;
use super::commands::{self, Definition, Level, guild};
use super::discord_text::OutsideText;
use super::guild_commands::{EntryCommand, Outcome};
use super::guild_ranks::GuildRanks;
use super::in_game::GameLine;
use super::limits::DailyLimit;
use super::officer_replies::Reply;
use super::rank_limits::RankAsked;
use super::{Action, Card, Core, Kick, PlayerUuid, Press, Rank};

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
    pub(super) command: OutsideText,
    // As the officer wrote it, until the player directory gives its spelling.
    pub(super) player: String,
    pub(super) lookup: Lookup,
    // The UUID that the bridge knew for the player when the officer asked, for the log entry of an
    // action that stops before the lookup.
    pub(super) named: Option<PlayerUuid>,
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
    // A kick of the purge, which its entry names beside the admin.
    pub(super) of_purge: bool,
}

pub(super) enum Work {
    // A guild command's game line. An action without one fails when it runs.
    InGame(Result<GameLine, LineError>),
    // A guild invite's game line, and the rank that the player gets on joining.
    Invite {
        line: Result<GameLine, LineError>,
        rank: Option<Rank>,
    },
    // A ban for its length, or without an end.
    Ban {
        length: Option<Duration>,
    },
    // A /logout after a saved login failed.
    RemoveSavedLogin,
}

// The player's UUID, which an invite, a ban, a rank change, and an officer's kick or mute check
// the player by.
pub(super) enum Lookup {
    // An admin's kick or mute, or a mute of everyone, runs without a check, and Hypixel answers
    // for an unknown name. The UUID if the bridge knew it when the action started, for Hypixel's
    // reply, the audit entry, and the head on the DMs.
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

// The kind of entry, which decides what counts for the level besides the admin users and the admin
// and officer roles.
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

    pub(super) fn on_panel(press: &Press) -> Self {
        Self {
            id: press.user,
            name: press.name.clone(),
            roles: press.roles.clone(),
            via: Via::Panel {
                manager: press.manager,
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
            command: commands::written(definition, arguments).into(),
            player: arguments.first().cloned().unwrap_or_default(),
            lookup: Lookup::NotNeeded(None),
            named: None,
            reason: String::new(),
            length: None,
            limit: None,
            approval: Approval::NotNeeded,
            question: None,
            rank: None,
            work,
            reply: None,
            invitation: None,
            of_purge: false,
        }
    }

    // A kick that belongs to another action, the purge or a ban, so it counts against no limit. Only
    // admins purge, and a ban counts against its own limit.
    pub(super) fn kick(
        player: &str,
        uuid: PlayerUuid,
        reason: &str,
        line: Result<GameLine, LineError>,
        officer: Officer,
    ) -> Self {
        let arguments = [player.to_string(), reason.to_string()];
        Self {
            reason: reason.into(),
            lookup: Lookup::NotNeeded(Some(uuid)),
            ..Self::new(&KICK, &arguments, officer, Work::InGame(line))
        }
    }

    // The command starts with the player as the first argument.
    pub(super) fn spell_player(&mut self, name: String) {
        let typed = format!("/{} {}", self.definition.name, self.player);
        if let Some(rest) = self.command.plain().strip_prefix(&typed) {
            self.command = format!("/{} {name}{rest}", self.definition.name).into();
        }
        self.player = name;
    }

    // The answer to the officer, where it goes, and the audit entry.
    fn answer(
        self,
        outcome: Outcome,
        ranks: &GuildRanks,
        at: SystemTime,
    ) -> (Option<Reply>, Card, Action) {
        let audit = self.outcome_entry(outcome.clone(), ranks, at);
        let (reply, color) = outcome.reply();
        let card = Card::titled(self.definition.title, &reply.to_string(), color);
        (self.reply, card, audit)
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

// A guild command that the action runs, whose outcome answers the officer.
impl EntryCommand for OfficerAction {
    fn definition(&self) -> &'static Definition {
        self.definition
    }

    fn player(&self) -> &str {
        &self.player
    }

    fn uuid(&self) -> Option<PlayerUuid> {
        self.player_uuid()
    }

    // Nobody waits for one kick of the purge.
    fn by_officer(&self) -> bool {
        !matches!(self.reply, Some(Reply::Purge))
    }

    fn credit(&self, outcome: &Outcome) -> Option<Credit> {
        let guild = guild::of(self.definition);
        let credited = guild.credit != guild::Credited::Nobody;
        (credited && matches!(outcome, Outcome::Answered(_))).then(|| Credit {
            label: format!("{} (Discord)", self.officer.asker.name),
            kick: (guild.credit == guild::Credited::Kicker).then(|| Kick::Discord {
                officer: self.officer.asker.id,
                reason: self.reason.clone(),
            }),
        })
    }

    fn answered(self: Box<Self>, core: &mut Core, outcome: Outcome, now: Instant) -> Vec<Action> {
        // The purge hears each outcome itself.
        if matches!(self.reply, Some(Reply::Purge)) {
            return core.purge_answered(*self, outcome, now);
        }
        let saved = core.keep_invite(&self, &outcome, now);
        let ended = core.invited_from_card(&self, &outcome);
        if !matches!(outcome, Outcome::Answered(_)) {
            core.left_open(&self);
        }
        let (reply, card, audit) = self.answer(outcome, core.guild_ranks(), core.wall_time(now));
        let answer = reply.and_then(|reply| core.answer_officer(reply, card));
        (answer.into_iter())
            .chain([audit])
            .chain(saved)
            .chain(ended)
            .collect()
    }
}
