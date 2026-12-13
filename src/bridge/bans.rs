use std::num::NonZeroU64;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::commands::guild::{self, GuildInput};
use super::commands::moderation::ModerationRequest;
use super::commands::{self, failure_embed, result_embed};
use super::embeds::{Embed, GREEN, RED, YELLOW, alert};
use super::lookups::PlayerId;
use super::panel_pages::Area;
use super::{Action, Core, Interaction, Response, in_game, mute_sync};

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
    // What waits for a player's UUID, by the lowercase name that was looked up.
    waiting: Vec<(String, Waiting)>,
}

enum Waiting {
    Ban(Request),
    Unban {
        officer: NonZeroU64,
        interaction: Interaction,
    },
    JoinRequest,
    Joined,
}

// A ban from /ban or the Bans page. Its reply was deferred.
struct Request {
    reason: String,
    length: Option<Duration>,
    officer: NonZeroU64,
    officer_name: String,
    interaction: Interaction,
}

impl Bans {
    pub fn new(list: Vec<Ban>) -> Self {
        Self {
            list,
            waiting: Vec::new(),
        }
    }

    pub(super) fn all(&self) -> &[Ban] {
        &self.list
    }

    // For a check that knows the player's UUID, such as one of a join request.
    pub(super) fn of(&self, uuid: &str) -> Option<&Ban> {
        self.list.iter().find(|ban| ban.uuid == uuid)
    }
}

pub(super) fn unix(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn ends(ban: &Ban) -> String {
    match ban.until {
        Some(until) => format!("<t:{}:f>", unix(until)),
        None => "No end".into(),
    }
}

fn ban_audit(ban: &Ban) -> Action {
    Action::audit(Embed {
        fields: vec![
            ("Member".into(), format!("<@{}>", ban.officer)),
            ("Player".into(), ban.player.clone()),
            ("Reason".into(), ban.reason.clone()),
            ("Ends".into(), ends(ban)),
        ],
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
            text => Some(
                mute_sync::length(text)
                    .ok_or("Write the duration as a number and a unit, for example 12h or 30d.")?,
            ),
        };
        // A banned member gets kicked with the reason, so it must fit into the kick.
        if self.kick_line(player, reason).len() > in_game::LINE_LIMIT {
            return Err("The reason is too long.".into());
        }
        self.bans.waiting.push((
            player.to_ascii_lowercase(),
            Waiting::Ban(Request {
                reason: reason.into(),
                length,
                officer,
                officer_name,
                interaction: interaction.clone(),
            }),
        ));
        let mut actions = vec![Action::Respond {
            interaction,
            response: Response::Deferred { ephemeral: true },
        }];
        actions.extend(self.resolve_uuid(player, now));
        Ok(actions)
    }

    pub(super) fn start_unban(
        &mut self,
        player: &str,
        officer: NonZeroU64,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        self.bans.waiting.push((
            player.to_ascii_lowercase(),
            Waiting::Unban {
                officer,
                interaction: interaction.clone(),
            },
        ));
        let mut actions = vec![Action::Respond {
            interaction,
            response: Response::Deferred { ephemeral: true },
        }];
        actions.extend(self.resolve_uuid(player, now));
        actions
    }

    // Without bans, the request goes to the officers at once.
    pub(super) fn join_requested(&mut self, player: &str, now: Instant) -> Vec<Action> {
        if self.bans.list.is_empty() {
            return self.join_request(player, "", true);
        }
        self.bans
            .waiting
            .push((player.to_ascii_lowercase(), Waiting::JoinRequest));
        self.resolve_uuid(player, now)
    }

    // Hypixel lets a player in without the bridge, such as through an officer's invite.
    pub(super) fn ban_check_on_join(
        &mut self,
        text: &str,
        player: &str,
        now: Instant,
    ) -> Vec<Action> {
        if self.bans.list.is_empty() || !text.ends_with(" joined the guild!") {
            return vec![];
        }
        self.bans
            .waiting
            .push((player.to_ascii_lowercase(), Waiting::Joined));
        self.resolve_uuid(player, now)
    }

    pub(super) fn bans_uuid_found(
        &mut self,
        asked: &str,
        found: &Result<PlayerId, String>,
        now: Instant,
    ) -> Vec<Action> {
        let key = asked.to_ascii_lowercase();
        let waiting: Vec<Waiting> = self
            .bans
            .waiting
            .extract_if(.., |(name, _)| *name == key)
            .map(|(_, waiting)| waiting)
            .collect();
        let mut actions = Vec::new();
        for waiting in waiting {
            actions.extend(match waiting {
                Waiting::Ban(request) => self.ban_found(request, found, now),
                Waiting::Unban {
                    officer,
                    interaction,
                } => self.unban_found(officer, interaction.token, found),
                Waiting::JoinRequest => self.join_request_checked(asked, found),
                Waiting::Joined => self.join_checked(asked, found),
            });
        }
        actions
    }

    fn ban_found(
        &mut self,
        request: Request,
        found: &Result<PlayerId, String>,
        now: Instant,
    ) -> Vec<Action> {
        let token = request.interaction.token.clone();
        let edit = |text: &str| {
            vec![Action::EditResponse {
                token: token.clone(),
                embed: failure_embed("Ban", text),
            }]
        };
        let player = match found {
            Ok(player) => player,
            Err(text) => return edit(text),
        };
        if self.bans.of(&player.uuid).is_some() {
            return edit(&format!("{} is already banned.", player.name));
        }
        let at = self.wall_time(now);
        let ban = Ban {
            uuid: player.uuid.clone(),
            player: player.name.clone(),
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
            let kick = ModerationRequest::kick(
                &ban.player,
                &ban.reason,
                line,
                request.officer,
                request.officer_name,
                token,
            );
            let question = format!("{text}\nKick {} now?", ban.player);
            self.confirm_later(kick, &question, request.interaction, now)
        };
        let audit = ban_audit(&ban);
        self.bans.list.push(ban);
        actions.extend([Action::SaveBans(self.bans.list.clone()), audit]);
        actions.extend(self.redraw_panels(|area| area == Area::Bans));
        actions
    }

    fn unban_found(
        &mut self,
        officer: NonZeroU64,
        token: String,
        found: &Result<PlayerId, String>,
    ) -> Vec<Action> {
        let index = match found {
            Ok(player) => match self
                .bans
                .list
                .iter()
                .position(|ban| ban.uuid == player.uuid)
            {
                Some(index) => index,
                None => {
                    return vec![Action::EditResponse {
                        token,
                        embed: failure_embed("Unban", &format!("{} is not banned.", player.name)),
                    }];
                }
            },
            Err(text) => {
                return vec![Action::EditResponse {
                    token,
                    embed: failure_embed("Unban", text),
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

    // A failed check leaves the decision to the officers, with the reason.
    fn join_request_checked(&self, player: &str, found: &Result<PlayerId, String>) -> Vec<Action> {
        match found.as_ref().map(|found| self.bans.of(&found.uuid)) {
            Ok(Some(ban)) => {
                let note = format!(
                    "This player is banned, so the request has no Accept button. Reason: {}",
                    ban.reason
                );
                self.join_request(player, &note, false)
            }
            Ok(None) => self.join_request(player, "", true),
            Err(text) => {
                let note = format!("Hybridge could not check the bans. {text}");
                self.join_request(player, &note, true)
            }
        }
    }

    fn join_checked(&mut self, player: &str, found: &Result<PlayerId, String>) -> Vec<Action> {
        let ban = match found {
            Ok(found) => match self.bans.of(&found.uuid) {
                Some(ban) => ban.clone(),
                None => return vec![],
            },
            Err(text) => {
                let text = format!("Hybridge could not check whether {player} is banned. {text}");
                return vec![Action::alert(alert(text, YELLOW))];
            }
        };
        let line = self.kick_line(player, &ban.reason);
        self.send_queue.push(line);
        let text = format!(
            "{player} joined the guild but is banned, so Hybridge kicks them. Reason: {}",
            ban.reason
        );
        vec![Action::alert(alert(text, RED))]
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

    fn kick_line(&self, player: &str, reason: &str) -> String {
        let mut input = GuildInput {
            player: player.into(),
            second: reason.into(),
            filtered_words: &self.settings.filtered_words,
            account: None,
            guild: None,
        };
        (guild::of(&guild::KICK).line)(&mut input).unwrap_or_default()
    }
}
