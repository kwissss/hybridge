use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::{Duration, Instant};

use super::chat_line::{self, ChatLine};
use super::commands::{self, Command, Definition, Level, audit_embed, result_embed};
use super::embeds::{GREEN, RED, YELLOW};
use super::{
    Action, Button, ButtonPress, Core, DiscordUser, Interaction, Outgoing, Response, in_game,
};

// Hypixel answers a guild command at once, so a longer wait means no answer.
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
// An officer who does not confirm a kick in this time runs /kick again.
const CONFIRM_TIMEOUT: Duration = Duration::from_secs(60);
const EXPIRED: &str = "Nobody confirmed the kick within a minute.";

// Hypixel's rejections of a guild command. A line that holds a colon is chat.
const COMMAND_REJECTIONS: [&str; 29] = [
    "You must be the Guild Master to use that command",
    "You do not have permission to use this command!",
    "Your guild rank does not have permission to use this!",
    "You do not have permission to kick people from the guild!",
    "You do not have permission to invite players!",
    "You cannot mute a guild member with a higher guild rank!",
    "You cannot mute yourself from the guild!",
    "You cannot mute someone for more than one month",
    "You cannot mute someone for less than a minute",
    "This player is already muted!",
    "You cannot kick this player!",
    "You cannot kick yourself from the guild!",
    "You can only promote up to your own rank",
    "You can only demote up to your own rank",
    "is the guild master so can't be promoted anymore!",
    "is the guild master so can't be demoted!",
    "is already the lowest rank you've created!",
    " is not in your guild!",
    "is already in another guild!",
    "is already in your guild!",
    "You cannot invite this player to your guild!",
    "You've already invited",
    "Your guild is full!",
    "Already in a guild!",
    "Can't find a player by the name of",
    "Invalid usage!",
    "is not muted!",
    "They already have that rank!",
    "I couldn't find a rank by the name of",
];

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
    kicks: HashMap<NonZeroU64, (ModerationRequest, Instant)>,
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
        let player = arguments.first().cloned().unwrap_or_default();
        // The player and the duration go into a guild command, so a space would add arguments.
        if !commands::valid_player_name(&player) {
            return refuse("That is not a valid player name.");
        }
        let second_argument = arguments.get(1).cloned().unwrap_or_default();
        let line = match definition.command {
            Command::Mute if !valid_duration(&second_argument) => {
                return refuse(
                    "Write the duration as a number and a unit, for example 30m, 12h, or 7d.",
                );
            }
            Command::Mute => format!("g mute {player} {second_argument}"),
            Command::SetRank if !valid_rank(&second_argument) => {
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
        if definition.command == Command::Kick {
            let embed = result_embed(
                definition.title,
                &format!("Kick {}? Reason: {second_argument}", request.player),
                YELLOW,
            );
            let buttons = vec![
                Button {
                    id: format!("kick-confirm:{}", interaction.id),
                    label: "Confirm",
                    danger: true,
                },
                Button {
                    id: format!("kick-cancel:{}", interaction.id),
                    label: "Cancel",
                    danger: false,
                },
            ];
            self.moderation
                .kicks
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
            Some(("kick-confirm", id)) => (true, id),
            Some(("kick-cancel", id)) => (false, id),
            _ => return vec![],
        };
        let expired =
            commands::failure_embed(commands::KICK.title, "This kick expired. Run /kick again.");
        let kick = id
            .parse()
            .ok()
            .and_then(|id| self.moderation.kicks.remove(&id));
        let Some((mut request, expires)) = kick else {
            return update(expired);
        };
        if now >= expires {
            let mut actions = update(expired);
            actions.push(audit(&request, EXPIRED, YELLOW));
            return actions;
        }
        if !confirmed {
            let mut actions = update(result_embed(
                commands::KICK.title,
                &format!("The kick of {} is cancelled.", request.player),
                YELLOW,
            ));
            actions.push(audit(&request, "The officer cancelled the kick.", YELLOW));
            return actions;
        }
        if !self.minecraft_up {
            let offline = "The bridge is not connected to Hypixel.";
            let mut actions = update(commands::failure_embed(commands::KICK.title, offline));
            actions.push(audit(&request, offline, RED));
            return actions;
        }
        let embed = result_embed(
            commands::KICK.title,
            &format!("Kicking {}…", request.player),
            YELLOW,
        );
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
        // Hypixel sometimes glues the closing dashed line to the reply.
        let parts = line
            .lines()
            .map(|part| part.trim().trim_end_matches('-'))
            .filter(|part| !part.is_empty() && !part.contains(':'));
        let mut answer = None;
        for part in parts {
            if succeeded(request, part, self.bridge_account.as_deref()) {
                answer = Some((part.to_string(), true));
                break;
            }
            // A line that rejects any send, such as one sent too fast, also rejects the command.
            if COMMAND_REJECTIONS
                .iter()
                .any(|rejection| part.contains(rejection))
                || matches!(chat_line::parse(part), Some(ChatLine::Rejected(_)))
            {
                answer = Some((part.to_string(), false));
                break;
            }
        }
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
        let reply = explained(&request, reply);
        (
            finish(request, reply, if success { GREEN } else { RED }),
            officer,
        )
    }

    pub(super) fn moderation_timeouts(&mut self, now: Instant) -> Vec<Action> {
        let expired: Vec<NonZeroU64> = self
            .moderation
            .kicks
            .iter()
            .filter(|(_, (_, expires))| now >= *expires)
            .map(|(&id, _)| id)
            .collect();
        let mut actions: Vec<Action> = expired
            .into_iter()
            .filter_map(|id| self.moderation.kicks.remove(&id))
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

// A mute, unmute, or kick names who did it, so one by an officer in the game does not count.
fn succeeded(request: &ModerationRequest, line: &str, bridge_account: Option<&str>) -> bool {
    let by_bridge = bridge_account.is_some_and(|account| mentions_player(line, account));
    let everyone = request.player.eq_ignore_ascii_case("everyone");
    let markers: &[&str] = match request.definition.command {
        Command::Mute if by_bridge && everyone => {
            return line.contains(" has muted the guild chat for ");
        }
        Command::Unmute if by_bridge && everyone => {
            return line.contains(" has unmuted the guild chat!");
        }
        Command::Mute if by_bridge => &[" has muted "],
        Command::Unmute if by_bridge => &[" has unmuted "],
        Command::Kick if by_bridge => &[" was kicked from the guild by "],
        Command::Promote => &[" was promoted from "],
        Command::Demote => &[" was demoted from "],
        // Hypixel shows a new rank as a promotion or a demotion.
        Command::SetRank => &[" was promoted from ", " was demoted from "],
        Command::Invite => &["You invited ", "You sent an offline invite to "],
        Command::Accept => &[" joined the guild!"],
        _ => return false,
    };
    markers.iter().any(|marker| line.contains(marker)) && mentions_player(line, &request.player)
}

// Hypixel writes a player with a rank in brackets and ends a line with punctuation.
fn mentions_player(line: &str, player: &str) -> bool {
    line.split([' ', '!', '.', ',', '\'', '[', ']'])
        .any(|word| word.eq_ignore_ascii_case(player))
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

// Without a join request, Hypixel reads /guild accept as accepting an invitation to the
// player's guild, and its refusal is about the bridge account, not the player.
fn explained(request: &ModerationRequest, reply: String) -> String {
    if request.definition.command == Command::Accept && reply == "Already in a guild!" {
        return format!(
            "{} has no request to join the guild. Hypixel: {reply}",
            request.player
        );
    }
    reply
}

fn officer_label(name: &str) -> String {
    format!("{name} (Discord)")
}

// A rank name goes last in the guild command, so a space in it adds no argument.
fn valid_rank(rank: &str) -> bool {
    (1..=32).contains(&rank.len())
        && rank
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
