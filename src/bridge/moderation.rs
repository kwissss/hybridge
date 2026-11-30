use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::commands::{self, Command, Definition, Level, audit_embed, result_embed};
use super::embeds::alert;
use super::embeds::{GREEN, RED, YELLOW};
use super::{
    AccountState, Action, Button, ButtonPress, Core, DiscordUser, Interaction, ONLINE_LINE,
    Outgoing, Response, in_game,
};
use super::{confirmations, replies};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);

pub(super) struct ModerationRequest {
    pub(super) definition: &'static Definition,
    pub(super) reply_token: String,
    officer: NonZeroU64,
    officer_name: String,
    // As the officer wrote it, for the audit entry.
    command: String,
    pub(super) player: String,
    line: String,
    // Set once the line goes out, so time in the send queue does not count.
    deadline: Option<Instant>,
    // What the command replaces, such as the MOTD before /motd clear, for the audit entry.
    pub(super) before: Option<String>,
}

#[derive(Default)]
pub struct Moderation {
    requests: VecDeque<ModerationRequest>,
    // Kicks that wait for the officer's confirmation, by the slash command's ID.
    pub(super) confirmations: HashMap<NonZeroU64, (ModerationRequest, Instant)>,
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
        // A new login is the way out of a broken session, so it works without Hypixel.
        if !self.minecraft_up && definition.command != Command::Logout {
            return refuse("The bridge is not connected to Hypixel.");
        }
        let mut player = arguments.first().cloned().unwrap_or_default();
        let second_argument = arguments.get(1).cloned().unwrap_or_default();
        let line = match definition.command {
            // Without a known guild name, Hypixel's guild info shows it first.
            Command::Leave => {
                player = self.guild_name.clone().unwrap_or_default();
                "g leave".into()
            }
            // A guild name goes last in the guild command, so a space in it adds no argument.
            Command::Join if !valid_name(&player) => {
                return refuse("That is not a valid guild name.");
            }
            Command::Join => format!("g join {player}"),
            // MOTD text shows in the game, so it passes the blocked words.
            Command::MotdAdd => {
                let (text, _) = in_game::censor(&player, &self.settings.blocked_words);
                format!("g motd add {text}")
            }
            // The line number comes before the text, so a space in it would shift the text.
            Command::MotdSet
                if !(1..=2).contains(&player.len())
                    || !player.bytes().all(|b| b.is_ascii_digit()) =>
            {
                return refuse("Write the line as a number, as /motd list shows it.");
            }
            Command::MotdSet => {
                let (text, _) = in_game::censor(&second_argument, &self.settings.blocked_words);
                format!("g motd set {player} {text}")
            }
            Command::MotdClear => "g motd clear".into(),
            Command::Slow => "g slow".into(),
            // A login in progress already waits for its link, so there is nothing to log out.
            Command::Logout => match &self.bridge_account {
                Some(account) => {
                    player = account.clone();
                    String::new()
                }
                None => {
                    return refuse(
                        "No bridge account is logged in. The login link is in the admin channel.",
                    );
                }
            },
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
            before: None,
        };
        if definition.command == Command::Leave && request.player.is_empty() {
            self.look_up_guild_then_leave(request, interaction.clone());
            return vec![Action::Respond {
                interaction,
                response: Response::Deferred { ephemeral: true },
            }];
        }
        if matches!(
            definition.command,
            Command::Kick | Command::Leave | Command::MotdClear | Command::Logout
        ) {
            let question = match definition.command {
                Command::Logout => format!(
                    "Log out **{}**? Nothing is relayed until someone logs in again with the \
                     link that follows.",
                    request.player
                ),
                Command::Kick => format!("Kick {}? Reason: {second_argument}", request.player),
                Command::MotdClear => "Clear the MOTD? All its lines go away.".into(),
                _ => confirmations::leave_question(&request.player),
            };
            return self.ask_to_confirm(request, &question, interaction, now);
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

    // The button is on a message that the officers share, so anyone there can press it.
    pub(super) fn accept_pressed(&mut self, press: ButtonPress, player: String) -> Vec<Action> {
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
            before: None,
        });
        vec![Action::Respond {
            interaction,
            response: Response::Update { embed },
        }]
    }

    pub(super) fn queue_moderation(&mut self, request: ModerationRequest) {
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
        let mut actions = self.expired_confirmations(now);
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

pub(super) fn audit(request: &ModerationRequest, reply: &str, color: u32) -> Action {
    let mut embed = audit_embed(
        request.definition.title,
        request.officer,
        &request.command,
        reply,
        color,
    );
    // Discord refuses an embed field over 1024 characters.
    if let Some(before) = &request.before {
        let mut before = before.clone();
        if before.len() > 1000 {
            let cut = (0..=1000)
                .rev()
                .find(|&end| before.is_char_boundary(end))
                .unwrap_or(0);
            before.truncate(cut);
            before.push('…');
        }
        embed.fields.push(("Before".into(), before));
    }
    Action::Audit(embed)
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
