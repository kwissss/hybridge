use std::fmt::Display;
use std::time::Duration;

use super::replies::mentions_player;
use super::run::without_signs;
use super::{Argument, Definition, Level, Run, valid_player_name};
use crate::bridge::cards::GREEN;
use crate::bridge::chat_line::ChatLine;
use crate::bridge::directory::{INVALID_NAME, Player};
use crate::bridge::game_permissions::GamePermission;
use crate::bridge::in_game::{GameLine, TooLong};
use crate::bridge::line_parser::Subject;
use crate::bridge::member_list::Membership;
use crate::bridge::officer_actions::OfficerAction;
use crate::bridge::officer_answers::{HypixelAnswer, Refusal};
use crate::bridge::{Core, Mark, PlayerUuid};

// What a guild command reads to build its game line.
pub struct GuildInput<'a> {
    // The first argument. A command that names something else puts that here, such as the
    // guild's name for /leave, so the question and the reply show it.
    pub(in crate::bridge) player: String,
    // The player's UUID, which the line then has instead of the name.
    pub(in crate::bridge) uuid: Option<PlayerUuid>,
    pub(in crate::bridge) second: String,
    pub(in crate::bridge) filtered_words: &'a [String],
    pub(in crate::bridge) account: Option<&'a str>,
    pub(in crate::bridge) guild: Option<&'a str>,
}

// Why a guild command has no game line.
#[derive(Clone)]
pub enum LineError {
    // An argument does not fit the command.
    Argument(&'static str),
    // Only a kick's reason is free text.
    Reason(TooLong),
}

impl LineError {
    pub(in crate::bridge) fn text(&self) -> &'static str {
        match self {
            LineError::Argument(text) => text,
            LineError::Reason(_) => "The reason is too long.",
        }
    }

    // For a kick that must go out, whatever part of its reason fits.
    pub(in crate::bridge) fn cut(self) -> Result<GameLine, Self> {
        match self {
            LineError::Argument(_) => Err(self),
            LineError::Reason(long) => Ok(long.cut()),
        }
    }
}

impl From<&'static str> for LineError {
    fn from(text: &'static str) -> Self {
        LineError::Argument(text)
    }
}

// A part of a chat line that might answer the command.
pub struct Reply<'a> {
    pub(in crate::bridge) line: &'a str,
    pub(in crate::bridge) player: &'a str,
    // The player's UUID, if the game line had it instead of the name.
    pub(in crate::bridge) uuid: Option<PlayerUuid>,
    // Whether a name belongs to another player than the one with the UUID.
    pub(in crate::bridge) somebody_elses: &'a dyn Fn(&str, PlayerUuid) -> bool,
    // A mute, unmute, or kick names who did it, so one by an officer in the game does not count.
    pub(in crate::bridge) by_bridge: bool,
    // The whole chat line as the bridge classified it, which can hold more than the part.
    pub(in crate::bridge) chat: Option<&'a ChatLine>,
    // The line is the guild's join line of the bridge account, by the player's UUID.
    pub(in crate::bridge) own_join: bool,
}

// A command that cannot be undone from Discord, so the member types the name first.
pub struct NameCheck {
    pub(in crate::bridge) title: &'static str,
    pub(in crate::bridge) label: &'static str,
    pub(in crate::bridge) action: &'static str,
    pub(in crate::bridge) wrong: &'static str,
    pub(in crate::bridge) doing: &'static str,
    // The red button of the question.
    pub(in crate::bridge) button: &'static str,
    // What a cancelled question cancelled, before the name.
    pub(in crate::bridge) cancelled: &'static str,
}

// How a guild command changes a guild rank, which the officer's rank limit must allow.
#[derive(PartialEq)]
pub enum RankChange {
    // To the rank that the second argument names, once the invited player joins. Without one,
    // the player keeps the guild's default rank, which needs no check.
    OnJoining,
    // A guild member to the rank that the second argument names.
    Named,
    // A guild member one rank up.
    Up,
    // A guild member one rank down.
    Down,
    // A guild member who keeps their rank, but whom a kick, a mute, or a ban acts on.
    Kept,
}

// Whom the guild notification of a success names in place of the bridge account.
#[derive(PartialEq)]
pub enum Credited {
    // No one who acted, as Hypixel's notice of an invite shows.
    Nobody,
    // The officer who ran it.
    Officer,
    // The officer who ran it, also in the departure that the kick leaves, with the reason.
    Kicker,
}

// What the second argument of a guild command is.
#[derive(PartialEq)]
pub enum Second {
    None,
    // A kick's reason, which the log entry and the guild notification of the kick show.
    Reason,
    // A mute's length, which the log entry shows as its end.
    Length,
    // A guild rank, which the officer's rank limit checks.
    Rank,
}

impl Second {
    // The labels of a form that asks for it, such as the member card's.
    pub(in crate::bridge) fn labels(&self) -> &'static [&'static str] {
        match self {
            Second::None => &[],
            Second::Reason => &["Reason"],
            Second::Length => &["Duration, such as 30m or 2 weeks"],
            Second::Rank => &["Rank"],
        }
    }
}

// How the log channel shows that a command on a player worked.
pub enum Done {
    Entry {
        header: &'static str,
        // For a player without a known UUID, whose entry has no head.
        icon: Mark,
        color: u32,
    },
    // Hypixel's answer says whether the player was promoted or demoted, and gives both ranks.
    RankChange,
}

pub struct Guild {
    // What the game line is, for the trace of its send, such as `g kick`.
    pub(in crate::bridge) kind: &'static str,
    // The game line, or why the arguments do not fit.
    pub(in crate::bridge) line: fn(&mut GuildInput) -> Result<GameLine, LineError>,
    // Whether a reply of Hypixel's shows that the command worked.
    pub(in crate::bridge) succeeded: fn(&Reply) -> bool,
    // What the officer must confirm before the command runs.
    pub(in crate::bridge) question: Option<Question>,
    pub(in crate::bridge) name_check: Option<&'static NameCheck>,
    // Hypixel's reply in Hybridge's own words, where Hypixel's misleads an officer on Discord.
    pub(in crate::bridge) explain: fn(&str, String) -> String,
    // What a success did to the player, for the private answer to an officer, and its color. None
    // for a line in an unknown form, which shows as it came.
    pub(in crate::bridge) success: fn(&HypixelAnswer) -> (Option<String>, u32),
    // Hypixel's refusal in the private answer, where it differs from `explain`.
    pub(in crate::bridge) refusal: fn(&HypixelAnswer) -> Option<String>,
    pub(in crate::bridge) credit: Credited,
    // A success sends an invite, which the bridge keeps until the player joins.
    pub(in crate::bridge) invites: bool,
    // Runs without a connection to Hypixel, because it is the way out of a broken session.
    pub(in crate::bridge) offline: bool,
    // Also runs with the command prefix from a bridge channel on Discord, never in the game.
    pub(in crate::bridge) prefix: bool,
    // The rank change, which passes the officer's rank limit before it runs.
    pub(in crate::bridge) rank: Option<RankChange>,
    pub(in crate::bridge) player_check: Option<PlayerCheck>,
    // The entry of a success in the log channel. None for a command without a header of its own.
    pub(in crate::bridge) done: Option<Done>,
    // The guild permission of the bridge account's rank that the game line needs. Hypixel's
    // refusal for it turns off every button and feature that needs it.
    pub(in crate::bridge) permission: Option<GamePermission>,
    pub(in crate::bridge) second: Second,
    // The player can be everyone, which Hypixel reads as the whole guild chat. The header of that
    // entry in the log channel.
    pub(in crate::bridge) everyone: Option<&'static str>,
    // The first argument is the bridge account's guild, which Hypixel's guild info names before
    // the question when the bridge does not know it yet.
    pub(in crate::bridge) names_guild: bool,
    // The core logs the bridge account out after the name check, and no game line goes out.
    pub(in crate::bridge) logs_out: bool,
    // Hypixel reads the line as accepting a join request only inside a guild, and as accepting
    // an invitation outside one.
    pub(in crate::bridge) accepts_join_request: bool,
    // Changes the guild that the bridge account is in, so it waits until an admin confirms
    // another guild.
    pub(in crate::bridge) changes_guild: bool,
}

// What the player must be for the command to run, checked once the player directory gives the
// UUID, or why not.
type PlayerCheck = fn(&Core, &Player) -> Result<(), Refusal>;

// Asked once the action knows its player.
pub(in crate::bridge) type Question = fn(&OfficerAction) -> String;

pub(super) const fn plain(
    kind: &'static str,
    line: fn(&mut GuildInput) -> Result<GameLine, LineError>,
    succeeded: fn(&Reply) -> bool,
) -> Guild {
    Guild {
        kind,
        line,
        succeeded,
        question: None,
        name_check: None,
        explain: as_hypixel_says,
        success: |_| (None, GREEN),
        refusal: |_| None,
        credit: Credited::Officer,
        invites: false,
        offline: false,
        prefix: false,
        rank: None,
        player_check: None,
        done: None,
        permission: None,
        second: Second::None,
        everyone: None,
        names_guild: false,
        logs_out: false,
        accepts_join_request: false,
        changes_guild: true,
    }
}

pub(super) const fn officer(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    arguments: &'static [Argument],
    guild: Guild,
) -> Definition {
    Definition {
        arguments,
        ..Definition::new(
            name,
            title,
            description,
            Level::Officer,
            Duration::ZERO,
            Run::Guild(guild),
        )
    }
}

// The guild command of a definition, for code that only ever sees guild commands.
pub(in crate::bridge) fn of(definition: &Definition) -> &Guild {
    match &definition.run {
        Run::Guild(guild) => guild,
        _ => unreachable!("/{} is not a guild command", definition.name),
    }
}

pub(in crate::bridge) fn name_check(definition: &Definition) -> &'static NameCheck {
    of(definition)
        .name_check
        .expect("only commands with a name check ask first")
}

fn as_hypixel_says(_: &str, reply: String) -> String {
    reply
}

// Before the first member list, the rank limit waits for it, and this check runs again then.
pub(super) fn in_guild(core: &Core, player: &Player) -> Result<(), Refusal> {
    match core.membership(player.uuid) {
        Membership::Outside => Err(Refusal::about("", player, " is not in the guild.")),
        Membership::MaybeRenamed => Err(Refusal::about(CANNOT_TELL.0, player, CANNOT_TELL.1)),
        Membership::In | Membership::Unknown => Ok(()),
    }
}

// For a player with `Membership::MaybeRenamed`.
pub(super) fn cannot_tell(player: impl Display) -> String {
    format!("{}{player}{}", CANNOT_TELL.0, CANNOT_TELL.1)
}

const CANNOT_TELL: (&str, &str) = (
    "Hybridge can't tell yet whether ",
    " is in the guild. Try again after their next login to Hypixel.",
);

// Hypixel takes a UUID in place of the name, and learns a new name only at the player's next login.
// A space in a name would add arguments.
pub(super) fn player(input: &GuildInput) -> Result<String, &'static str> {
    if !valid_player_name(&input.player) {
        return Err(INVALID_NAME);
    }
    Ok(match input.uuid {
        Some(uuid) => uuid.to_string(),
        None => input.player.clone(),
    })
}

// A rank or guild name goes last in the guild command, so a space in it adds no argument.
pub(super) fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'_')
}

// Hypixel can answer a line with a UUID with an older name of the player.
pub(super) fn names_player(reply: &Reply, subject: &Subject, markers: &[&str]) -> bool {
    let Some(marker) = markers.iter().find(|marker| reply.line.contains(**marker)) else {
        return false;
    };
    let older_name = |uuid| {
        (subject.name(reply.line, marker))
            .map(without_signs)
            .is_some_and(|name| valid_player_name(name) && !(reply.somebody_elses)(name, uuid))
    };
    mentions_player(reply.line, reply.player) || reply.uuid.is_some_and(older_name)
}

pub(super) fn everyone(reply: &Reply) -> bool {
    reply.uuid.is_none() && reply.player.eq_ignore_ascii_case("everyone")
}
