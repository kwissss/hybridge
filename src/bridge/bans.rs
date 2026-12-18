use std::num::NonZeroU64;
use std::time::{Instant, SystemTime};

use super::commands::approvals::Approval;
use super::commands::bans::BAN;
use super::commands::guild;
use super::commands::{self, Level, failure_embed, result_embed};
use super::directory::{Player, Unknown, Waiting};
use super::embeds::{Embed, GREEN, YELLOW, unix};
use super::officer_actions::{OfficerAction, Reply, Work};
use super::panel_pages::Area;
use super::{Action, Core, Interaction, Part, Response, durations, in_game};

// A player whom the guild keeps out. It follows the UUID, so a new name does not escape it.
#[derive(Debug, Clone, PartialEq)]
pub struct Ban {
    // Lowercase, without dashes.
    pub uuid: String,
    // The name when the ban was set.
    pub player: String,
    pub reason: String,
    pub officer: NonZeroU64,
    pub at: SystemTime,
    // None for a ban without an end.
    pub until: Option<SystemTime>,
}

#[derive(Default)]
pub struct Bans {
    list: Vec<Ban>,
    pub(super) finding: Waiting<BanFinding>,
}

pub(super) enum BanFinding {
    // The ban, and the interaction whose deferred response it edits.
    Ban(Box<OfficerAction>, Interaction),
    Unban {
        officer: NonZeroU64,
        interaction: Interaction,
    },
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

    pub(super) fn of(&self, uuid: &str) -> Option<&Ban> {
        self.list.iter().find(|ban| ban.uuid == uuid)
    }
}

fn ends(ban: &Ban) -> String {
    match ban.until {
        Some(until) => format!("<t:{}:f>", unix(until)),
        None => "No end".into(),
    }
}

fn ban_audit(ban: &Ban, approval: Approval) -> Action {
    let mut fields = vec![
        ("Member".into(), format!("<@{}>", ban.officer)),
        ("Player".into(), ban.player.clone()),
        ("Reason".into(), ban.reason.clone()),
        ("Ends".into(), ends(ban)),
    ];
    if let Approval::By(approver) = approval {
        fields.push(("Approved by".into(), format!("<@{approver}>")));
    }
    Action::audit(Embed {
        fields,
        ..result_embed("Ban", "", GREEN)
    })
}

impl Core {
    // The arguments are the player, the reason, and an optional duration, as /ban and the
    // form of the Bans page give them.
    pub(super) fn start_ban(
        &mut self,
        arguments: &[String],
        officer: NonZeroU64,
        officer_name: String,
        level: Level,
        interaction: Interaction,
        now: Instant,
    ) -> Result<Vec<Action>, String> {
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
            second: reason.into(),
            ..self.asked(
                &BAN,
                arguments,
                officer,
                officer_name,
                level,
                Work::Ban { length, uuid: None },
            )
        };
        Ok(self.pass_gates(action, Reply::New(interaction), now))
    }

    // The gate of a ban that waits for the player directory.
    pub(super) fn find_ban_uuid(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let answer = match &reply {
            Reply::New(interaction) => Some(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Deferred { ephemeral: true },
            }),
            Reply::Approved(interaction) => Some(Action::Respond {
                interaction: interaction.clone(),
                response: Response::Update {
                    embed: result_embed(BAN.title, &action.running(), YELLOW),
                },
            }),
            _ => None,
        };
        let Some(interaction) = reply.interaction().cloned() else {
            return vec![];
        };
        let player = action.player.clone();
        let finding = BanFinding::Ban(Box::new(action), interaction);
        self.bans.finding.push(&player, finding);
        let found = self.find_uuid(&player, now);
        answer.into_iter().chain(found).collect()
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
        let finding = BanFinding::Unban {
            officer,
            interaction,
        };
        self.bans.finding.push(player, finding);
        actions.extend(self.find_uuid(player, now));
        actions
    }

    // The player is the name as the player directory knows it.
    pub(super) fn ban_found(
        &mut self,
        mut action: OfficerAction,
        interaction: Interaction,
        found: Result<Player, Unknown>,
        now: Instant,
    ) -> Vec<Action> {
        let edit = |text: &str| {
            vec![Action::EditResponse {
                token: interaction.token.clone(),
                embed: failure_embed("Ban", text),
            }]
        };
        let Player { uuid, name } = match found {
            Ok(player) => player,
            Err(unknown) => return edit(&unknown.text()),
        };
        if self.bans.of(&uuid).is_some() {
            return edit(&format!("{name} is already banned."));
        }
        action.player = name;
        if let Work::Ban { uuid: found, .. } = &mut action.work {
            *found = Some(uuid);
        }
        self.pass_gates(action, Reply::Deferred(interaction), now)
    }

    pub(super) fn run_ban(
        &mut self,
        action: OfficerAction,
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let Work::Ban {
            length,
            uuid: Some(uuid),
        } = action.work
        else {
            unreachable!("the UUID lookup comes before the run")
        };
        let Some(interaction) = reply.interaction().cloned() else {
            return vec![];
        };
        let at = self.wall_time(now);
        let ban = Ban {
            uuid,
            player: action.player,
            reason: action.second,
            officer: action.officer,
            at,
            until: length.map(|length| at + length),
        };
        let until = ban
            .until
            .map(|until| format!(" until <t:{}:f>", unix(until)))
            .unwrap_or_default();
        let text = format!("Banned **{}**{until}. Reason: {}", ban.player, ban.reason);
        // Without a member list, the player may still be in the guild.
        let mut actions = if self.roster_lists(&ban.uuid) == Some(false) {
            vec![Action::EditResponse {
                token: interaction.token,
                embed: result_embed("Ban", &text, GREEN),
            }]
        } else {
            let line = self.kick_line(&ban.player, &ban.reason);
            let mut kick = OfficerAction::kick(
                &ban.player,
                &ban.reason,
                line,
                action.officer,
                action.officer_name,
                action.level,
            );
            // An approved ban brings its kick along.
            kick.approval = match action.approval {
                Approval::By(approver) => Approval::By(approver),
                _ => self.approval(&guild::KICK, action.level),
            };
            kick.question = Some(format!("{text}\nKick {} now?", ban.player));
            self.pass_gates(kick, Reply::Deferred(interaction), now)
        };
        let audit = ban_audit(&ban, action.approval);
        self.bans.list.push(ban);
        actions.extend([Action::Save(Part::Bans(self.bans.list.clone())), audit]);
        actions.extend(self.redraw_panels(|area| area == Area::Bans));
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
                    embed: failure_embed("Unban", &text),
                }];
            }
        };
        let text = format!("Lifted the ban of **{}**.", self.bans.list[index].player);
        let mut actions = vec![Action::EditResponse {
            token,
            embed: result_embed("Unban", &text, GREEN),
        }];
        actions.extend(self.lift_ban(index, officer));
        actions.extend(self.redraw_panels(|area| area == Area::Bans));
        actions
    }

    pub(super) fn lift_ban(&mut self, index: usize, officer: NonZeroU64) -> Vec<Action> {
        let ban = self.bans.list.remove(index);
        vec![
            Action::Save(Part::Bans(self.bans.list.clone())),
            Action::audit(Embed {
                fields: vec![
                    ("Member".into(), format!("<@{officer}>")),
                    ("Player".into(), ban.player),
                ],
                ..result_embed("Unban", "", GREEN)
            }),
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
            let text = format!("The ban of {} ended.", ban.player);
            Action::audit(result_embed("Ban", &text, YELLOW))
        }));
        actions.extend(self.redraw_panels(|area| area == Area::Bans));
        actions
    }

    pub(super) fn kick_line(&self, player: &str, reason: &str) -> String {
        self.guild_line(&guild::KICK, player, reason)
    }
}
