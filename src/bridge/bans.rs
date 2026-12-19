use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::audit_entries::moderation_entry;
use super::cards::{GREEN, YELLOW, escaped, unix};
use super::commands::approvals::Approval;
use super::commands::bans::BAN;
use super::commands::guild::{self, RankChange};
use super::commands::{self, Level, failure_card};
use super::directory::{Player, Unknown, Waiting};
use super::officer_actions::{Asker, Lookup, OfficerAction, Reply, Work};
use super::rank_limits::RankAsked;
use super::{Action, Card, Core, Interaction, Part, PlayerUuid, Response, durations, in_game};

// A player whom the guild keeps out. It follows the UUID, so a new name does not escape it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ban {
    pub uuid: PlayerUuid,
    pub reason: String,
    pub officer: NonZeroU64,
    pub at: SystemTime,
    // None for a ban without an end.
    pub until: Option<SystemTime>,
}

#[derive(Default)]
pub struct Bans {
    list: Vec<Ban>,
    // Unbans, by the officer, and the interaction whose deferred response they edit.
    pub(super) finding: Waiting<(NonZeroU64, Interaction)>,
}

impl Bans {
    pub fn new(list: Vec<Ban>) -> Self {
        Self {
            list,
            finding: Waiting::default(),
        }
    }

    pub(super) fn all(&self) -> &[Ban] {
        &self.list
    }

    pub(super) fn of(&self, uuid: PlayerUuid) -> Option<&Ban> {
        self.list.iter().find(|ban| ban.uuid == uuid)
    }
}

fn ends(ban: &Ban) -> String {
    match ban.until {
        Some(until) => format!("<t:{}:f>", unix(until)),
        None => "No end".into(),
    }
}

fn ban_audit(ban: &Ban, player: &str, approval: Approval) -> Action {
    let mut facts = vec![
        ("Player", escaped(player)),
        ("By", format!("<@{}>", ban.officer)),
        ("Reason", ban.reason.clone()),
        ("Until", ends(ban)),
    ];
    if let Approval::By(approver) = approval {
        facts.push(("Approved by", format!("<@{approver}>")));
    }
    moderation_entry("Player banned", "", GREEN, Some(ban.uuid), &facts)
}

impl Core {
    // The arguments are the player, the reason, and an optional duration, as /ban and the
    // form of the Bans page give them.
    pub(super) fn start_ban(
        &mut self,
        arguments: &[String],
        asker: Asker,
        reply: Reply,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
        let (officer, reply) = match self.pass_level(&BAN, asker, arguments, reply, None) {
            Ok(passed) => passed,
            Err(refused) => return Ok(refused),
        };
        let argument = |index: usize| arguments.get(index).map_or("", |text| text.trim());
        let (player, reason, duration) = (argument(0), argument(1), argument(2));
        if !commands::valid_player_name(player) {
            return Err("That is not a valid player name.".into());
        }
        if reason.is_empty() {
            return Err("Write why the player is banned.".into());
        }
        let length = match duration {
            "" => None,
            text => Some(durations::parse(text).ok_or(durations::UNREADABLE)?),
        };
        // A banned member gets kicked with the reason, so it must fit into the kick.
        if self.kick_line(player, reason).len() > in_game::LINE_LIMIT {
            return Err("The reason is too long.".into());
        }
        let action = OfficerAction {
            player: player.into(),
            lookup: Lookup::NotLookedUp,
            reason: reason.into(),
            // Admins have no rank limit.
            rank: (officer.level < Level::Admin).then(|| RankAsked {
                change: &RankChange::Kept,
                named: String::new(),
            }),
            ..self.asked(&BAN, arguments, officer, Work::Ban { length })
        };
        Ok(self.pass_gates(action, reply, now))
    }

    pub(super) fn ban_check(&self, player: &Player) -> Result<(), String> {
        match self.bans.of(player.uuid) {
            Some(_) => Err(format!("{} is already banned.", player.name)),
            None => Ok(()),
        }
    }

    pub(super) fn start_unban(
        &mut self,
        player: &str,
        officer: NonZeroU64,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        let mut actions = vec![Action::Respond {
            interaction: interaction.clone(),
            response: Response::Deferred { ephemeral: true },
        }];
        self.bans.finding.push(player, (officer, interaction));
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
        let (running, reply) = match reply {
            Reply::Approved(interaction) => {
                let card = Card::titled(BAN.title, &action.running(), YELLOW);
                let running = Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::UpdateCard(card),
                };
                (Some(running), Reply::Deferred(interaction))
            }
            other => (None, other),
        };
        let (Work::Ban { length }, Lookup::Found(uuid)) = (action.work, action.lookup) else {
            unreachable!("a ban runs once the player directory gave the UUID")
        };
        let at = self.wall_time(now);
        let player = action.player;
        let ban = Ban {
            uuid,
            reason: action.reason,
            officer: action.officer.asker.id,
            at,
            until: length.map(|length| at + length),
        };
        let until = ban
            .until
            .map(|until| format!(" until <t:{}:f>", unix(until)))
            .unwrap_or_default();
        let text = format!("Banned **{player}**{until}. Reason: {}", ban.reason);
        let mut actions: Vec<Action> = running.into_iter().collect();
        // Without a member list, the player may still be in the guild.
        if self.listed(ban.uuid) == Some(false) {
            actions.extend(reply.answer(Card::titled("Ban", &text, GREEN)));
        } else {
            let line = self.kick_line(&player, &ban.reason);
            let level = action.officer.level;
            let officer = action.officer;
            let mut kick = OfficerAction::kick(&player, ban.uuid, &ban.reason, line, officer);
            // An approved ban brings its kick along.
            kick.approval = match action.approval {
                Approval::By(approver) => Approval::By(approver),
                _ => self.approval(&guild::KICK, level),
            };
            kick.question = Some(format!("{text}\nKick {player} now?"));
            actions.extend(self.pass_gates(kick, reply, now));
        }
        let audit = ban_audit(&ban, &player, action.approval);
        let uuid = ban.uuid;
        self.bans.list.push(ban);
        actions.extend([Action::Save(Part::Bans(self.bans.list.clone())), audit]);
        actions.extend(self.ban_left_queue(uuid, now));
        actions
    }

    pub(super) fn unban_found(
        &mut self,
        officer: NonZeroU64,
        token: String,
        found: Result<Player, Unknown>,
    ) -> Vec<Action> {
        let found = found.map_err(|unknown| unknown.text()).and_then(|player| {
            let index = self
                .bans
                .list
                .iter()
                .position(|ban| ban.uuid == player.uuid);
            index.ok_or_else(|| format!("{} is not banned.", player.name))
        });
        let index = match found {
            Ok(index) => index,
            Err(text) => {
                return vec![Action::EditResponse {
                    token,
                    card: failure_card("Unban", &text),
                }];
            }
        };
        let uuid = &self.bans.list[index].uuid;
        let text = format!("Lifted the ban of **{}**.", self.shown_name(uuid));
        let mut actions = vec![Action::EditResponse {
            token,
            card: Card::titled("Unban", &text, GREEN),
        }];
        actions.extend(self.lift_ban(index, officer));
        actions
    }

    pub(super) fn lift_ban(&mut self, index: usize, officer: NonZeroU64) -> Vec<Action> {
        let ban = self.bans.list.remove(index);
        let player = self.shown_name(&ban.uuid).to_string();
        let facts = [
            ("Player", escaped(&player)),
            ("By", format!("<@{officer}>")),
        ];
        vec![
            Action::Save(Part::Bans(self.bans.list.clone())),
            moderation_entry("Ban lifted", "", GREEN, Some(ban.uuid), &facts),
        ]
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
        actions.extend(ended.iter().map(|ban| {
            let facts = [
                ("Player", escaped(self.shown_name(&ban.uuid))),
                ("Reason", ban.reason.clone()),
            ];
            moderation_entry("Ban ended", "", YELLOW, Some(ban.uuid), &facts)
        }));
        actions
    }

    pub(super) fn kick_line(&self, player: &str, reason: &str) -> String {
        self.guild_line(&guild::KICK, player, reason)
    }
}
