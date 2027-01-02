use std::collections::{BTreeSet, HashSet};
use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::cards::{GREEN, RED, unix};
use super::commands::approvals::Approval;
use super::commands::ban::BAN;
use super::commands::guild::{LineError, RankChange};
use super::commands::kick::KICK;
use super::commands::moderation::PassedCommand;
use super::commands::{self, Level};
use super::directory::{INVALID_NAME, Player, Waiting};
use super::discord_text::OutsideText;
use super::in_game::GameLine;
use super::log_entry::LogEntry;
use super::officer_actions::{Asker, Lookup, OfficerAction, Work};
use super::officer_answers::{Refusal, answer_card, bold_player, reason_fact};
use super::officer_replies::Reply;
use super::rank_limits::RankAsked;
use super::typed_uuids::{UuidCommand, typed_uuid};
use super::{
    Action, Card, CommandAnswer, Core, Link, Mark, Part, PlayerUuid, Requester, durations,
};

// A player whom the guild keeps out. It follows the UUID, so a new name does not escape it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ban {
    pub uuid: PlayerUuid,
    pub reason: String,
    pub officer: NonZeroU64,
    pub at: SystemTime,
    // None for a ban without an end.
    pub until: Option<SystemTime>,
    // The ban found the player in the guild and asked the officer whether to kick them, so a
    // member list kicks nobody until the bridge sees the player outside the guild.
    pub left_to_officer: bool,
    // The Discord accounts that were linked to the player while the ban ran. An unlink keeps them.
    pub accounts: BTreeSet<NonZeroU64>,
}

#[derive(Default)]
pub struct Bans {
    list: Vec<Ban>,
    // Unbans, by the officer, and who asked.
    pub(super) finding: Waiting<(NonZeroU64, Requester)>,
    // A join line and a member list can both find the same banned player, who gets one kick.
    pub(super) kicking: HashSet<PlayerUuid>,
    // A kick didn't go out while the bridge could be in another guild or in none. The next list
    // that counts then checks each member, because the kept members can have the banned player
    // already.
    pub(super) kick_missed: bool,
}

impl Bans {
    pub fn new(list: Vec<Ban>) -> Self {
        Self {
            list,
            ..Self::default()
        }
    }

    pub(super) fn all(&self) -> &[Ban] {
        &self.list
    }

    pub(super) fn of(&self, uuid: PlayerUuid) -> Option<&Ban> {
        self.list.iter().find(|ban| ban.uuid == uuid)
    }

    // Whether a ban holds for the Discord account, whatever its current link.
    pub(super) fn hold_for(&self, account: NonZeroU64) -> bool {
        self.list.iter().any(|ban| ban.accounts.contains(&account))
    }

    pub(super) fn left_to_officer(&self, uuid: PlayerUuid) -> Option<&Ban> {
        self.of(uuid).filter(|ban| ban.left_to_officer)
    }
}

fn ends(ban: &Ban) -> String {
    match ban.until {
        Some(until) => format!("<t:{}:f>", unix(until)),
        None => "No end".into(),
    }
}

pub(super) fn until_text(ban: &Ban) -> String {
    ban.until
        .map(|until| format!(" until <t:{}:f>", unix(until)))
        .unwrap_or_default()
}

fn banned_member_question(kick: &OfficerAction) -> String {
    format!(
        "Hybridge banned {}, but they're still in the guild. Do you want to kick them now?\n{}",
        kick.shown_player(),
        reason_fact(&kick.reason)
    )
}

fn ban_audit(ban: &Ban, player: &str, approval: Approval) -> Action {
    let approver = match approval {
        Approval::By(approver) => Some(format!("<@{approver}>")),
        _ => None,
    };
    let entry = LogEntry::new(Mark::Banned, "Player banned", RED)
        .about(Some(ban.uuid))
        .fact("Player", OutsideText::from(player))
        .fact("By", format!("<@{}>", ban.officer))
        .fact_if("Approved by", approver)
        .fact("Until", ends(ban))
        .fact("Reason", OutsideText::from(&ban.reason));
    Action::audit(entry)
}

impl Core {
    // The arguments are the player, the reason, and an optional duration, as /ban and the
    // form of the Bans page give them.
    pub(super) fn start_ban(
        &mut self,
        arguments: &[String],
        uuid: Option<PlayerUuid>,
        asker: Asker,
        reply: Reply,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        let (officer, reply) = match self.pass_level(&BAN, asker, arguments, reply, None) {
            Ok(passed) => passed,
            Err(refused) => return Ok(refused),
        };
        let mut command = PassedCommand {
            definition: &BAN,
            arguments: arguments.to_vec(),
            officer,
            reply,
        };
        let Some(uuid) = typed_uuid(&BAN, arguments) else {
            return self.start_passed_ban(command, uuid, now);
        };
        let Some(player) = self.player_with(uuid) else {
            return Ok(self.wait_for_name(uuid, UuidCommand::Ban(command), now));
        };
        command.arguments[0] = player.name.plain().into();
        self.start_passed_ban(command, Some(uuid), now)
    }

    pub(super) fn ban_with_name(
        &mut self,
        mut command: PassedCommand,
        player: Player,
        now: Instant,
    ) -> Vec<Action> {
        command.arguments[0] = player.name.plain().into();
        let reply = command.reply.clone();
        let started = self.start_passed_ban(command, Some(player.uuid), now);
        started.unwrap_or_else(|text| {
            let answer = self.answer_officer(reply, self.refusal(text));
            answer.into_iter().collect()
        })
    }

    fn start_passed_ban(
        &mut self,
        command: PassedCommand,
        uuid: Option<PlayerUuid>,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        let PassedCommand {
            arguments,
            officer,
            reply,
            ..
        } = command;
        let argument = |index: usize| arguments.get(index).map_or("", |text| text.trim());
        let (player, reason, duration) = (argument(0), argument(1), argument(2));
        if !commands::valid_player_name(player) {
            return Err(INVALID_NAME.into());
        }
        if reason.is_empty() {
            return Err("Write why the player is banned.".into());
        }
        let length = match duration {
            "" => None,
            text => Some(durations::parse(text).ok_or(durations::UNREADABLE)?),
        };
        // A banned member gets kicked with the reason, so it must fit into the kick.
        if let Err(error) = self.guild_line(&KICK, player, None, reason) {
            return Err(error.text().into());
        }
        let action = OfficerAction {
            player: player.into(),
            lookup: uuid.map_or(Lookup::NotLookedUp, Lookup::Found),
            reason: reason.into(),
            // Admins have no rank limit.
            rank: (officer.level < Level::Admin).then(|| RankAsked {
                change: &RankChange::Kept,
                named: String::new(),
            }),
            ..self.asked(&BAN, &arguments, officer, Work::Ban { length })
        };
        Ok(self.pass_gates(action, reply, now))
    }

    pub(super) fn ban_check(&self, player: &Player) -> Result<(), Refusal> {
        if self.bridge_account.is(player.uuid) {
            let refusal =
                Refusal::about("", player, " is the bridge account, so you can't ban it.");
            return Err(refusal);
        }
        match self.bans.of(player.uuid) {
            Some(_) => Err(Refusal::about("", player, " is already banned.")),
            None => Ok(()),
        }
    }

    // The running ban that counts for a Discord member: the one of their linked player, or else the
    // last one to end of those that hold for their account.
    pub(super) fn ban_of(&self, member: NonZeroU64, now: Instant) -> Option<&Ban> {
        let linked = self.links.of_discord(member).map(|link| link.uuid);
        let wall = self.wall_time(now);
        (self.bans.list.iter())
            .filter(|ban| Some(ban.uuid) == linked || ban.accounts.contains(&member))
            // A message or a command can come before the event that removes an ended ban.
            .filter(|ban| ban.until.is_none_or(|until| wall < until))
            .max_by_key(|ban| (Some(ban.uuid) == linked, ban.until.is_none(), ban.until))
    }

    pub(super) fn linked_during_ban(&mut self, link: &Link) -> Option<Action> {
        let mut bans = self.bans.list.iter_mut();
        let ban = bans.find(|ban| ban.uuid == link.uuid)?;
        let added = ban.accounts.insert(link.discord);
        added.then(|| Action::Save(Part::Bans(self.bans.list.clone())))
    }

    // The answer to a message of a Discord member whom a ban keeps out.
    pub(super) fn banned_reply(
        &self,
        member: NonZeroU64,
        display: &OutsideText,
        now: Instant,
    ) -> Option<Card> {
        let ban = self.ban_of(member, now)?;
        let name = self.shown_name(&ban.uuid);
        let until = until_text(ban);
        let text = format!(
            "{display}, {name} is banned from the guild{until}, so this message didn't reach the game. Ask an officer about the ban."
        );
        Some(Card::new(RED, None, vec![text], Vec::new()))
    }

    pub(super) fn start_unban(
        &mut self,
        player: &str,
        officer: NonZeroU64,
        requester: Requester,
        now: Instant,
    ) -> Vec<Action> {
        let (wait, requester) = requester.waits(true);
        let mut actions: Vec<Action> = wait.into_iter().collect();
        self.bans.finding.push(player, (officer, requester));
        actions.extend(self.find_uuid(player, now));
        actions
    }

    pub(super) fn run_ban(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        // The kick's question edits the second officer's request, so the request says first
        // that the ban runs.
        let (running, reply) = reply.runs_now(&action);
        let (Work::Ban { length }, Lookup::Found(uuid)) = (action.work, action.lookup) else {
            unreachable!("a ban runs once the player directory gave the UUID")
        };
        let at = self.wall_time(now);
        let player = action.player;
        // A player whom the member list does not show outside the guild may still be in it.
        let in_guild = !self.membership(uuid).treat_as_outsider();
        let ban = Ban {
            uuid,
            reason: action.reason,
            officer: action.officer.asker.id,
            at,
            until: length.map(|length| at + length),
            left_to_officer: in_guild,
            accounts: (self.link_of_uuid(uuid).into_iter())
                .map(|link| link.discord)
                .collect(),
        };
        let text = format!(
            "Hybridge banned {}{}.\n{}",
            bold_player(Some(uuid), player.as_str()),
            until_text(&ban),
            reason_fact(&ban.reason)
        );
        let mut actions: Vec<Action> = running.into_iter().collect();
        if !in_guild {
            actions.extend(self.answer_officer(reply, answer_card(text, RED)));
        } else {
            let line = self.cut_kick_line(&player, ban.uuid, &ban.reason);
            let level = action.officer.level;
            let officer = action.officer;
            let mut kick = OfficerAction::kick(&player, ban.uuid, &ban.reason, line, officer);
            // An approved ban brings its kick along.
            kick.approval = match action.approval {
                Approval::By(approver) => Approval::By(approver),
                _ => self.approval(&KICK, level),
            };
            if let Some(why) = self.guild_refusal() {
                self.left_open(&kick);
                let text = format!("{text}\nNo kick yet. {why}");
                actions.extend(self.answer_officer(reply, answer_card(text, RED)));
            } else {
                kick.question = Some(banned_member_question);
                actions.extend(self.pass_gates(kick, reply, now));
            }
        }
        let audit = ban_audit(&ban, &player, action.approval);
        let uuid = ban.uuid;
        self.bans.list.push(ban);
        actions.extend([Action::Save(Part::Bans(self.bans.list.clone())), audit]);
        actions.extend(self.ban_left_waitlist(uuid, now));
        actions.extend(self.ban_on_join_cards(uuid));
        actions
    }

    pub(super) fn unban_found(
        &mut self,
        officer: NonZeroU64,
        requester: Requester,
        found: Result<Player, Refusal>,
    ) -> Vec<Action> {
        let found = found.and_then(|player| {
            let index = self
                .bans
                .list
                .iter()
                .position(|ban| ban.uuid == player.uuid);
            index.ok_or_else(|| Refusal::about("", &player, " is not banned."))
        });
        let index = match found {
            Ok(index) => index,
            Err(refusal) => {
                let answer = CommandAnswer::on_discord(self.refusal(refusal)).private();
                return self.answer(requester, answer);
            }
        };
        let uuid = self.bans.list[index].uuid;
        let player = bold_player(Some(uuid), self.shown_name(&uuid).plain());
        let text = format!("Hybridge lifted the ban of {player}.");
        let answer = CommandAnswer::on_discord(answer_card(text, GREEN)).private();
        let mut actions = self.answer(requester, answer);
        actions.extend(self.lift_ban(index, officer));
        actions
    }

    pub(super) fn lift_ban(&mut self, index: usize, officer: NonZeroU64) -> Vec<Action> {
        let ban = self.bans.list.remove(index);
        let entry = self.ban_over("Ban lifted", &ban, Some(officer));
        vec![Action::Save(Part::Bans(self.bans.list.clone())), entry]
    }

    fn ban_over(&self, header: &'static str, ban: &Ban, by: Option<NonZeroU64>) -> Action {
        let entry = LogEntry::new(Mark::Success, header, GREEN)
            .about(Some(ban.uuid))
            .fact("Player", self.shown_name(&ban.uuid))
            .fact_if("By", by.map(|by| format!("<@{by}>")))
            .fact("Reason of the ban", OutsideText::from(&ban.reason));
        Action::audit(entry)
    }

    // A player whom the bridge sees outside the guild gets a kick when a list shows them again.
    pub(super) fn bans_outside(&mut self) -> Vec<Action> {
        let outside: Vec<PlayerUuid> = (self.bans.list.iter())
            .filter(|ban| ban.left_to_officer && self.membership(ban.uuid).may_take_away())
            .map(|ban| ban.uuid)
            .collect();
        if outside.is_empty() {
            return vec![];
        }
        for ban in &mut self.bans.list {
            if outside.contains(&ban.uuid) {
                ban.left_to_officer = false;
            }
        }
        vec![Action::Save(Part::Bans(self.bans.list.clone()))]
    }

    pub(super) fn expire_bans(&mut self, now: Instant) -> Vec<Action> {
        let wall = self.wall_time(now);
        let ended: Vec<Ban> = self
            .bans
            .list
            .extract_if(.., |ban| ban.until.is_some_and(|until| wall >= until))
            .collect();
        if ended.is_empty() {
            return vec![];
        }
        let mut actions = vec![Action::Save(Part::Bans(self.bans.list.clone()))];
        actions.extend((ended.iter()).map(|ban| self.ban_over("Ban ended", ban, None)));
        actions
    }

    // The kick of a player whose ban stands, or of the purge, which must go out. The filtered
    // words and the player's name can change after the reason was checked, so it is cut to fit.
    pub(super) fn cut_kick_line(
        &self,
        player: &str,
        uuid: PlayerUuid,
        reason: &str,
    ) -> Result<GameLine, LineError> {
        self.guild_line(&KICK, player, Some(uuid), reason)
            .or_else(LineError::cut)
    }
}
