use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime};

use super::commands::approvals::{Approval, ApprovalRequest};
use super::commands::bans::BAN;
use super::commands::guild;
use super::commands::moderation::ModerationRequest;
use super::commands::{self, Level, failure_embed, result_embed};
use super::embeds::{Embed, GREEN, YELLOW, unix};
use super::limits::DailyLimit;
use super::lookups::UuidUse;
use super::panel_pages::Area;
use super::{Action, Core, Interaction, Response, durations, in_game};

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
}

// A ban from /ban or the Bans page, while Mojang looks up the UUID. Its reply was deferred.
pub struct BanRequest {
    reason: String,
    length: Option<Duration>,
    pub(super) officer: NonZeroU64,
    officer_name: String,
    pub(super) interaction: Interaction,
    // None for an admin.
    limit: Option<DailyLimit>,
    // As the officer wrote it, for the alert of a reached limit.
    pub(super) command: String,
    pub(super) approval: Approval,
}

impl Bans {
    pub fn new(list: Vec<Ban>) -> Self {
        Self { list }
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

// Only admins have no daily limit.
fn asker(limit: Option<DailyLimit>) -> Level {
    if limit.is_some() {
        Level::Officer
    } else {
        Level::Admin
    }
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
        let command = commands::written(&BAN, arguments);
        let limit = (level < Level::Admin).then_some(DailyLimit::Ban);
        if let Some(limit) = limit
            && let Some((text, alert)) = self.over_limit(officer, limit, &command, now)
        {
            let response = Response::Embed {
                embed: failure_embed(BAN.title, &text),
                ephemeral: true,
            };
            return Ok(vec![
                Action::Respond {
                    interaction,
                    response,
                },
                alert,
            ]);
        }
        let request = BanRequest {
            reason: reason.into(),
            length,
            officer,
            officer_name,
            interaction: interaction.clone(),
            limit,
            command,
            approval: self.approval(&BAN, level),
        };
        if request.approval == Approval::Needed {
            let privately = |embed| Response::Embed {
                embed,
                ephemeral: true,
            };
            let request = ApprovalRequest::Ban(request, player.into());
            return Ok(self.ask_approval(request, interaction, privately, now));
        }
        let mut actions = vec![Action::Respond {
            interaction,
            response: Response::Deferred { ephemeral: true },
        }];
        actions.extend(self.find_uuid(player, UuidUse::Ban(request), now));
        Ok(actions)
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
        let purpose = UuidUse::Unban {
            officer,
            interaction,
        };
        actions.extend(self.find_uuid(player, purpose, now));
        actions
    }

    pub(super) fn find_uuid(
        &mut self,
        player: &str,
        purpose: UuidUse,
        now: Instant,
    ) -> Vec<Action> {
        let outcomes = self.lookups.find_uuid(player.into(), purpose, now);
        self.lookup_outcomes(outcomes, now)
    }

    // The player is Mojang's spelling of the name.
    pub(super) fn ban_found(
        &mut self,
        request: BanRequest,
        player: &str,
        uuid: Result<String, String>,
        now: Instant,
    ) -> Vec<Action> {
        let token = request.interaction.token.clone();
        let edit = |text: &str| {
            vec![Action::EditResponse {
                token: token.clone(),
                embed: failure_embed("Ban", text),
            }]
        };
        let uuid = match uuid {
            Ok(uuid) => uuid,
            Err(text) => return edit(&text),
        };
        if self.bans.of(&uuid).is_some() {
            return edit(&format!("{player} is already banned."));
        }
        // Other bans of the officer may have run during the lookup.
        if let Some(limit) = request.limit
            && let Some((text, alert)) =
                self.over_limit(request.officer, limit, &request.command, now)
        {
            let mut actions = edit(&text);
            actions.push(alert);
            return actions;
        }
        let at = self.wall_time(now);
        let ban = Ban {
            uuid,
            player: player.into(),
            reason: request.reason,
            officer: request.officer,
            at,
            until: request.length.map(|length| at + length),
        };
        let until = ban
            .until
            .map(|until| format!(" until <t:{}:f>", unix(until)))
            .unwrap_or_default();
        let text = format!("Banned **{}**{until}. Reason: {}", ban.player, ban.reason);
        // Without a member list, the player may still be in the guild.
        let mut actions = if self.roster_lists(&ban.player) == Some(false) {
            vec![Action::EditResponse {
                token,
                embed: result_embed("Ban", &text, GREEN),
            }]
        } else {
            let line = self.kick_line(&ban.player, &ban.reason);
            let mut kick = ModerationRequest::kick(
                &ban.player,
                &ban.reason,
                line,
                request.officer,
                request.officer_name,
                token,
            );
            // An approved ban brings its kick along.
            kick.approval = match request.approval {
                Approval::By(approver) => Approval::By(approver),
                _ => self.approval(&guild::KICK, asker(request.limit)),
            };
            let question = format!("{text}\nKick {} now?", ban.player);
            self.confirm_later(kick, &question, request.interaction, now)
        };
        let audit = ban_audit(&ban, request.approval);
        let counted = request
            .limit
            .map(|limit| self.count_use(ban.officer, limit, now));
        self.bans.list.push(ban);
        actions.extend([Action::SaveBans(self.bans.list.clone()), audit]);
        actions.extend(counted);
        actions.extend(self.redraw_panels(|area| area == Area::Bans));
        actions
    }

    pub(super) fn unban_found(
        &mut self,
        officer: NonZeroU64,
        token: String,
        player: &str,
        uuid: Result<String, String>,
    ) -> Vec<Action> {
        let found = uuid.and_then(|uuid| {
            let index = self.bans.list.iter().position(|ban| ban.uuid == uuid);
            index.ok_or_else(|| format!("{player} is not banned."))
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
            Action::SaveBans(self.bans.list.clone()),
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
        let mut actions = vec![Action::SaveBans(self.bans.list.clone())];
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
