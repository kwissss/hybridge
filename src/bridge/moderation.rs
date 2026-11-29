use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::{self, Command, Definition, Level, audit_embed, result_embed};
use super::embeds::alert;
use super::embeds::{GREEN, RED, YELLOW};
use super::replies;
use super::{
    AccountState, Action, Button, ButtonPress, Core, DiscordUser, Interaction, ModalSubmit,
    ONLINE_LINE, Outgoing, Response, in_game,
};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
// An officer who does not confirm a kick in this time runs /kick again.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(60);
const EXPIRED: &str = "Nobody confirmed it within a minute.";

struct ModerationRequest {
    definition: &'static Definition,
    reply_token: String,
    officer: NonZeroU64,
    officer_name: String,
    // As the officer wrote it, for the audit entry.
    command: String,
    player: String,
    line: String,
    // Set once the line goes out, so time in the send queue does not count.
    deadline: Option<Instant>,
}

#[derive(Default)]
pub struct Moderation {
    requests: VecDeque<ModerationRequest>,
    // Kicks that wait for the officer's confirmation, by the slash command's ID.
    confirmations: HashMap<NonZeroU64, (ModerationRequest, Instant)>,
}

impl Core {
    pub(super) fn start_moderation(
        &mut self,
        definition: &'static Definition,
        arguments: Vec<String>,
        officer: NonZeroU64,
        author: &DiscordUser,
        interaction: Interaction,
        now: Instant,
    ) -> Vec<Action> {
        let command = commands::written(definition, &arguments);
        let refuse = |text: &str| {
            vec![
                Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::Embed {
                        embed: commands::failure_embed(definition.title, text),
                        ephemeral: true,
                    },
                },
                Action::Audit(audit_embed(definition.title, officer, &command, text, RED)),
            ]
        };
        if !self.minecraft_up {
            return refuse("The bridge is not connected to Hypixel.");
        }
        let mut player = arguments.first().cloned().unwrap_or_default();
        let second_argument = arguments.get(1).cloned().unwrap_or_default();
        let line = match definition.command {
            // The confirmation asks for the guild's name, which only its online list shows.
            Command::Leave => {
                let Some(guild) = self.guild_name.clone() else {
                    return refuse("Run /online first, so Hybridge learns the guild name.");
                };
                player = guild;
                "g leave".into()
            }
            // A guild name goes last in the guild command, so a space in it adds no argument.
            Command::Join if !valid_name(&player) => {
                return refuse("That is not a valid guild name.");
            }
            Command::Join => format!("g join {player}"),
            // The player and the duration go into a guild command, so a space would add arguments.
            _ if !commands::valid_player_name(&player) => {
                return refuse("That is not a valid player name.");
            }
            Command::Mute if !valid_duration(&second_argument) => {
                return refuse(
                    "Write the duration as a number and a unit, for example 30m, 12h, or 7d.",
                );
            }
            Command::Mute => format!("g mute {player} {second_argument}"),
            Command::SetRank if !valid_name(&second_argument) => {
                return refuse("That is not a valid rank name.");
            }
            Command::SetRank => format!("g setrank {player} {second_argument}"),
            Command::Kick => {
                let (reason, _) = in_game::censor(&second_argument, &self.settings.blocked_words);
                format!("g kick {player} {reason}")
            }
            _ => format!("g {} {player}", definition.name),
        };
        if line.len() > in_game::LINE_LIMIT {
            return refuse("The reason is too long.");
        }
        let request = ModerationRequest {
            definition,
            reply_token: interaction.token.clone(),
            officer,
            officer_name: author.display_name.clone(),
            command,
            player,
            line,
            deadline: None,
        };
        if matches!(definition.command, Command::Kick | Command::Leave) {
            let question = match definition.command {
                Command::Kick => format!("Kick {}? Reason: {second_argument}", request.player),
                _ => format!(
                    "Leave **{}**? Nothing is relayed until the bridge account joins a guild again.",
                    request.player
                ),
            };
            let embed = result_embed(definition.title, &question, YELLOW);
            let buttons = vec![
                Button {
                    id: format!("confirm:{}", interaction.id),
                    label: "Confirm",
                    danger: true,
                },
                Button {
                    id: format!("cancel:{}", interaction.id),
                    label: "Cancel",
                    danger: false,
                },
            ];
            self.moderation
                .confirmations
                .insert(interaction.id, (request, now + CONFIRM_TIMEOUT));
            return vec![Action::Respond {
                interaction,
                response: Response::Buttons { embed, buttons },
            }];
        }
        self.queue_moderation(request);
        vec![Action::Respond {
            interaction,
            response: Response::Deferred { ephemeral: true },
        }]
    }

    // An account in no guild has nothing to relay, so it takes the first invitation at once:
    // Hypixel lets an invitation expire after 5 minutes. /leave undoes a wrong one.
    pub(super) fn invited(&mut self, inviter: &str, guild: &str) -> Vec<Action> {
        let in_guild = matches!(
            self.account_state,
            Some(AccountState::Speaking | AccountState::Muted)
        );
        if in_guild || !commands::valid_player_name(inviter) {
            return vec![];
        }
        // The online line right after shows at once whether the account joined.
        for text in [format!("g accept {inviter}"), ONLINE_LINE.into()] {
            self.send_queue.push_back(Outgoing {
                text,
                origin: None,
                last_part: true,
            });
        }
        vec![Action::Alert(alert(
            format!("The bridge account accepts {inviter}'s invitation to join {guild}."),
            YELLOW,
        ))]
    }

    // Officers see join requests where they talk, or else where alerts go.
    pub(super) fn join_request(&self, player: &str) -> Vec<Action> {
        let channel = self
            .settings
            .officer_channel
            .or(self.settings.admin_channel);
        let Some(channel) = channel.filter(|_| commands::valid_player_name(player)) else {
            return vec![];
        };
        vec![Action::PostButtons {
            channel,
            embed: commands::join_request_embed(player),
            buttons: vec![Button {
                id: format!("join-accept:{player}"),
                label: "Accept",
                danger: false,
            }],
        }]
    }

    pub(super) fn button_pressed(&mut self, press: ButtonPress, now: Instant) -> Vec<Action> {
        if let Some(player) = press.button.strip_prefix("join-accept:") {
            let player = player.to_string();
            return self.accept_pressed(press, player);
        }
        let ButtonPress {
            interaction,
            button,
            ..
        } = press;
        let update = |embed| {
            vec![Action::Respond {
                interaction: interaction.clone(),
                response: Response::Update { embed },
            }]
        };
        let (confirmed, id) = match button.split_once(':') {
            Some(("confirm", id)) => (true, id),
            Some(("cancel", id)) => (false, id),
            _ => return vec![],
        };
        let confirmation = id
            .parse()
            .ok()
            .and_then(|id| self.moderation.confirmations.remove(&id));
        let Some((mut request, expires)) = confirmation else {
            return update(commands::failure_embed(
                "Expired",
                "This confirmation expired. Run the command again.",
            ));
        };
        let title = request.definition.title;
        if now >= expires {
            let text = format!(
                "This confirmation expired. Run /{} again.",
                request.definition.name
            );
            let mut actions = update(commands::failure_embed(title, &text));
            actions.push(audit(&request, EXPIRED, YELLOW));
            return actions;
        }
        if !confirmed {
            let mut actions = update(result_embed(title, "Cancelled.", YELLOW));
            actions.push(audit(&request, "Cancelled before it ran.", YELLOW));
            return actions;
        }
        // Leaving cannot be undone from Discord, so the operator types the guild's name.
        if request.definition.command == Command::Leave {
            let response = Response::Modal {
                id: format!("check:{id}"),
                title: "Leave the guild".into(),
                label: "Guild name".into(),
                description: format!("Type {} to leave it.", request.player),
            };
            self.moderation
                .confirmations
                .insert(id.parse().expect("the ID parsed above"), (request, expires));
            return vec![Action::Respond {
                interaction,
                response,
            }];
        }
        if !self.minecraft_up {
            let offline = "The bridge is not connected to Hypixel.";
            let mut actions = update(commands::failure_embed(title, offline));
            actions.push(audit(&request, offline, RED));
            return actions;
        }
        let embed = result_embed(title, &format!("Kicking {}…", request.player), YELLOW);
        request.reply_token = interaction.token.clone();
        self.queue_moderation(request);
        update(embed)
    }

    // The button is on a message that the officers share, so anyone there can press it.
    fn accept_pressed(&mut self, press: ButtonPress, player: String) -> Vec<Action> {
        let ButtonPress {
            interaction,
            user,
            author,
            roles,
            ..
        } = press;
        let definition = &commands::ACCEPT;
        let command = commands::written(definition, std::slice::from_ref(&player));
        let refuse = |text: &str| {
            vec![
                Action::Respond {
                    interaction: interaction.clone(),
                    response: Response::Embed {
                        embed: commands::failure_embed(definition.title, text),
                        ephemeral: true,
                    },
                },
                Action::Audit(audit_embed(definition.title, user, &command, text, RED)),
            ]
        };
        if self.level_of(&roles) < Level::Officer {
            return refuse("Only officers can accept join requests.");
        }
        if !commands::valid_player_name(&player) {
            return vec![];
        }
        if !self.minecraft_up {
            return refuse("The bridge is not connected to Hypixel.");
        }
        let embed = result_embed(
            definition.title,
            &format!("{} accepts {player}…", author.display_name),
            YELLOW,
        );
        self.queue_moderation(ModerationRequest {
            definition,
            reply_token: interaction.token.clone(),
            officer: user,
            officer_name: author.display_name,
            command,
            line: format!("g accept {player}"),
            player,
            deadline: None,
        });
        vec![Action::Respond {
            interaction,
            response: Response::Update { embed },
        }]
    }

    pub(super) fn modal_submitted(&mut self, submit: ModalSubmit, now: Instant) -> Vec<Action> {
        let ModalSubmit {
            interaction,
            modal,
            value,
        } = submit;
        let Some(id) = modal
            .strip_prefix("check:")
            .and_then(|id| id.parse::<NonZeroU64>().ok())
        else {
            return vec![];
        };
        let Some((mut request, expires)) = self.moderation.confirmations.remove(&id) else {
            return vec![Action::Respond {
                interaction,
                response: Response::Update {
                    embed: commands::failure_embed(
                        "Expired",
                        "This confirmation expired. Run the command again.",
                    ),
                },
            }];
        };
        let title = request.definition.title;
        let refuse = |text: &str, interaction: Interaction| Action::Respond {
            interaction,
            response: Response::Embed {
                embed: commands::failure_embed(title, text),
                ephemeral: true,
            },
        };
        if now >= expires {
            let text = format!(
                "This confirmation expired. Run /{} again.",
                request.definition.name
            );
            return vec![refuse(&text, interaction), audit(&request, EXPIRED, YELLOW)];
        }
        if !value.trim().eq_ignore_ascii_case(&request.player) {
            let text = format!(
                "That is not the guild's name. Type **{}** to leave it.",
                request.player
            );
            self.moderation.confirmations.insert(id, (request, expires));
            return vec![refuse(&text, interaction)];
        }
        if !self.minecraft_up {
            let offline = "The bridge is not connected to Hypixel.";
            return vec![refuse(offline, interaction), audit(&request, offline, RED)];
        }
        let embed = result_embed(title, &format!("Leaving **{}**…", request.player), YELLOW);
        request.reply_token = interaction.token.clone();
        self.queue_moderation(request);
        vec![Action::Respond {
            interaction,
            response: Response::Update { embed },
        }]
    }

    fn queue_moderation(&mut self, request: ModerationRequest) {
        self.send_queue.push_back(Outgoing {
            text: request.line.clone(),
            origin: None,
            last_part: true,
        });
        self.moderation.requests.push_back(request);
    }

    pub(super) fn moderation_sent(&mut self, line: &str, now: Instant) {
        if let Some(request) = self
            .moderation
            .requests
            .iter_mut()
            .find(|request| request.deadline.is_none() && request.line == line)
        {
            request.deadline = Some(now + REPLY_TIMEOUT);
        }
    }

    // Hypixel answers guild commands in order, so a reply belongs to the oldest one.
    // The second value names the officer for the guild activity notice of the same line.
    pub(super) fn moderation_reply(&mut self, line: &str) -> (Vec<Action>, Option<String>) {
        let Some(request) = self.moderation.requests.front() else {
            return (vec![], None);
        };
        if request.deadline.is_none() {
            return (vec![], None);
        }
        let answer = replies::answer(
            request.definition.command,
            &request.player,
            line,
            self.bridge_account.as_deref(),
        );
        let Some((reply, success)) = answer else {
            return (vec![], None);
        };
        let request = self
            .moderation
            .requests
            .pop_front()
            .expect("the request is still pending");
        // The notices of an invite or an accepted request name no one who acted.
        let officer = (success
            && !matches!(
                request.definition.command,
                Command::Invite | Command::Accept
            ))
        .then(|| officer_label(&request.officer_name));
        let reply = replies::explained(request.definition.command, &request.player, reply);
        (
            finish(request, reply, if success { GREEN } else { RED }),
            officer,
        )
    }

    pub(super) fn moderation_timeouts(&mut self, now: Instant) -> Vec<Action> {
        let expired: Vec<NonZeroU64> = self
            .moderation
            .confirmations
            .iter()
            .filter(|(_, (_, expires))| now >= *expires)
            .map(|(&id, _)| id)
            .collect();
        let mut actions: Vec<Action> = expired
            .into_iter()
            .filter_map(|id| self.moderation.confirmations.remove(&id))
            .map(|(request, _)| audit(&request, EXPIRED, YELLOW))
            .collect();
        while let Some(request) = self.moderation.requests.pop_front() {
            if request.deadline.is_none_or(|deadline| now < deadline) {
                self.moderation.requests.push_front(request);
                break;
            }
            actions.extend(finish(request, "Hypixel did not answer.".into(), YELLOW));
        }
        actions
    }
}

fn finish(request: ModerationRequest, reply: String, color: u32) -> Vec<Action> {
    let audit = audit(&request, &reply, color);
    vec![
        Action::EditResponse {
            token: request.reply_token,
            embed: result_embed(request.definition.title, &reply, color),
        },
        audit,
    ]
}

fn audit(request: &ModerationRequest, reply: &str, color: u32) -> Action {
    Action::Audit(audit_embed(
        request.definition.title,
        request.officer,
        &request.command,
        reply,
        color,
    ))
}

fn officer_label(name: &str) -> String {
    format!("{name} (Discord)")
}

// A rank or guild name goes last in the guild command, so a space in it adds no argument.
fn valid_name(name: &str) -> bool {
    (1..=32).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b' ' || byte == b'_')
}

// Hypixel takes a number and a unit, such as 30m, 12h, or 7d.
fn valid_duration(duration: &str) -> bool {
    let Some(number) = duration.strip_suffix(['s', 'm', 'h', 'd']) else {
        return false;
    };
    (1..=4).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit())
}

// The bridge account carried out the action, so the notice names the officer instead.
// Promotions and demotions name no one, so the officer goes at the end.
pub fn credit(text: &str, bridge_account: Option<&str>, officer: &str) -> String {
    let found = bridge_account.and_then(|account| Some((text.find(account)?, account.len())));
    let Some((start, length)) = found else {
        return format!("{text} by {officer}");
    };
    // The rank in brackets before the name goes with it.
    let rank_start = text[..start]
        .strip_suffix(' ')
        .and_then(|before| before.strip_suffix(']'))
        .and_then(|before| before.rfind('['))
        .unwrap_or(start);
    format!(
        "{}{officer}{}",
        &text[..rank_start],
        &text[start + length..]
    )
}
