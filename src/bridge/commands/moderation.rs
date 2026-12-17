use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::time::Instant;

use super::approvals::{Approval, ApprovalRequest};
use super::guild::{self, GuildInput, LEAVE};
use crate::bridge::awaiting::{NO_ANSWER, Waiter};
use crate::bridge::commands::replies;
use crate::bridge::commands::{self, Definition, Level, audit_embed, result_embed};
use crate::bridge::embeds::alert;
use crate::bridge::embeds::{GREEN, RED, YELLOW};
use crate::bridge::limits::DailyLimit;
use crate::bridge::{
    Action, Button, ButtonPress, Core, DiscordUser, Interaction, ONLINE_LINE, Response, in_game,
};

pub(in crate::bridge) struct ModerationRequest {
    pub(in crate::bridge) definition: &'static Definition,
    pub(in crate::bridge) reply_token: String,
    pub(in crate::bridge) officer: NonZeroU64,
    officer_name: String,
    // As the officer wrote it, for the audit entry.
    pub(in crate::bridge) command: String,
    pub(in crate::bridge) player: String,
    line: String,
    // The daily limit that the officer who asked uses up when the action runs. None for an
    // admin and for a command without a limit.
    pub(in crate::bridge) limit: Option<DailyLimit>,
    pub(in crate::bridge) approval: Approval,
}

impl ModerationRequest {
    // The kick that a ban of a guild member asks about, as if the officer ran /kick.
    pub(in crate::bridge) fn kick(
        player: &str,
        reason: &str,
        line: String,
        officer: NonZeroU64,
        officer_name: String,
        reply_token: String,
        limited: bool,
    ) -> Self {
        Self {
            definition: &guild::KICK,
            reply_token,
            officer,
            officer_name,
            command: commands::written(&guild::KICK, &[player.into(), reason.into()]),
            player: player.into(),
            line,
            limit: limited.then_some(DailyLimit::Kick),
            approval: Approval::NotNeeded,
        }
    }
}

#[derive(Default)]
pub struct Moderation {
    requests: VecDeque<ModerationRequest>,
    // Kicks that wait for the officer's confirmation, by the slash command's ID.
    pub(in crate::bridge) confirmations: HashMap<NonZeroU64, (ModerationRequest, Instant)>,
    // Requests that wait for a second officer, by the ID of the asking interaction, with
    // their end.
    pub(in crate::bridge) approvals: HashMap<NonZeroU64, (ApprovalRequest, Instant)>,
}

impl Core {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::bridge) fn start_moderation(
        &mut self,
        definition: &'static Definition,
        arguments: Vec<String>,
        officer: NonZeroU64,
        author: &DiscordUser,
        level: Level,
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
                Action::audit(audit_embed(definition.title, officer, &command, text, RED)),
            ]
        };
        let guild = guild::of(definition);
        if !self.connections.minecraft() && !guild.offline {
            return refuse("The bridge is not connected to Hypixel.");
        }
        let mut input = GuildInput {
            player: arguments.first().cloned().unwrap_or_default(),
            second: arguments.get(1).cloned().unwrap_or_default(),
            filtered_words: &self.settings.filtered_words,
            account: self.bridge_account.name(),
            guild: self.bridge_account.guild(),
        };
        let line = match (guild.line)(&mut input) {
            Ok(line) => line,
            Err(problem) => return refuse(problem),
        };
        let (player, second_argument) = (input.player, input.second);
        if line.len() > in_game::LINE_LIMIT {
            return refuse("The reason is too long.");
        }
        let limit = DailyLimit::of(definition).filter(|_| level < Level::Admin);
        if let Some(limit) = limit
            && let Some((text, alert)) = self.over_limit(officer, limit, &command, now)
        {
            let mut actions = refuse(&text);
            actions.push(alert);
            return actions;
        }
        let request = ModerationRequest {
            definition,
            reply_token: interaction.token.clone(),
            officer,
            officer_name: author.display_name.clone(),
            command,
            player,
            line,
            limit,
            approval: self.approval(definition, level),
        };
        if definition.name == LEAVE.name && request.player.is_empty() {
            self.look_up_guild_then_leave(request, interaction.clone());
            return vec![Action::Respond {
                interaction,
                response: Response::Deferred { ephemeral: true },
            }];
        }
        if let Some(question) = guild.question {
            let question = question(&request.player, &second_argument);
            return self.ask_to_confirm(request, &question, interaction, now);
        }
        if request.approval == Approval::Needed {
            let privately = |embed| Response::Embed {
                embed,
                ephemeral: true,
            };
            return self.ask_approval(ApprovalRequest::Guild(request), interaction, privately, now);
        }
        let mut actions = vec![Action::Respond {
            interaction,
            response: Response::Deferred { ephemeral: true },
        }];
        actions.extend(
            request
                .limit
                .map(|limit| self.count_use(officer, limit, now)),
        );
        self.queue_moderation(request);
        actions
    }

    // An account in no guild has nothing to relay, so it takes the first invitation at once:
    // Hypixel lets an invitation expire after 5 minutes. /leave undoes a wrong one.
    pub(in crate::bridge) fn invited(&mut self, inviter: &str, guild: &str) -> Vec<Action> {
        let in_guild = self.bridge_account.in_guild();
        if in_guild || !commands::valid_player_name(inviter) {
            return vec![];
        }
        // The online line right after shows at once whether the account joined.
        for text in [format!("g accept {inviter}"), ONLINE_LINE.into()] {
            self.send_queue.push(text);
        }
        vec![Action::alert(alert(
            format!("The bridge account accepts {inviter}'s invitation to join {guild}."),
            YELLOW,
        ))]
    }

    // Officers see join requests where they talk, or else where alerts go. The note says what
    // the bridge found out about the player.
    pub(in crate::bridge) fn join_request(
        &self,
        player: &str,
        note: &str,
        accept: bool,
    ) -> Vec<Action> {
        let channel = self.settings.officer_channel.or(self.settings.log_channel);
        let Some(channel) = channel.filter(|_| commands::valid_player_name(player)) else {
            return vec![];
        };
        let mut embed = commands::join_request_embed(player);
        embed.description = note.into();
        let buttons = accept
            .then(|| Button {
                id: format!("join-accept:{player}"),
                label: "Accept",
                danger: false,
            })
            .into_iter()
            .collect();
        vec![Action::PostButtons {
            channel,
            embed,
            buttons,
        }]
    }

    // The button is on a message that the officers share, so anyone there can press it.
    pub(in crate::bridge) fn accept_pressed(
        &mut self,
        press: ButtonPress,
        player: String,
    ) -> Vec<Action> {
        let ButtonPress {
            interaction,
            user,
            author,
            roles,
            ..
        } = press;
        let definition = &guild::ACCEPT;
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
                Action::audit(audit_embed(definition.title, user, &command, text, RED)),
            ]
        };
        if self.level_of(&roles) < Level::Officer {
            return refuse("Only officers can accept join requests.");
        }
        if !commands::valid_player_name(&player) {
            return vec![];
        }
        if !self.connections.minecraft() {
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
            limit: None,
            approval: Approval::NotNeeded,
        });
        vec![Action::Respond {
            interaction,
            response: Response::Update { embed },
        }]
    }

    pub(in crate::bridge) fn queue_moderation(&mut self, request: ModerationRequest) {
        self.send_queue.push(request.line.clone());
        self.awaiting.push(Waiter::Moderation, &request.line);
        self.moderation.requests.push_back(request);
    }

    // Hypixel answers guild commands in order, so a reply belongs to the oldest one.
    // The second value names the officer for the guild notifications notice of the same line.
    pub(in crate::bridge) fn moderation_reply(
        &mut self,
        line: &str,
    ) -> (Vec<Action>, Option<String>) {
        if !self.awaiting.order().contains(&Waiter::Moderation) {
            return (vec![], None);
        }
        let Some(request) = self.moderation.requests.front() else {
            return (vec![], None);
        };
        let guild = guild::of(request.definition);
        let answer = replies::answer(
            guild.succeeded,
            &request.player,
            line,
            self.bridge_account.name(),
        );
        let Some((reply, success)) = answer else {
            return (vec![], None);
        };
        let request = self
            .moderation
            .requests
            .pop_front()
            .expect("the request is still pending");
        self.awaiting.done(Waiter::Moderation);
        let officer = (success && guild.credit).then(|| officer_label(&request.officer_name));
        let reply = (guild.explain)(&request.player, reply);
        (
            finish(request, reply, if success { GREEN } else { RED }),
            officer,
        )
    }

    // The oldest command got no answer in time.
    pub(in crate::bridge) fn moderation_expired(&mut self) -> Vec<Action> {
        match self.moderation.requests.pop_front() {
            Some(request) => finish(request, NO_ANSWER.into(), YELLOW),
            None => vec![],
        }
    }

    // The game line of a guild command that the bridge runs on its own, for a valid player.
    pub(in crate::bridge) fn guild_line(
        &self,
        definition: &Definition,
        player: &str,
        second: &str,
    ) -> String {
        let mut input = GuildInput {
            player: player.into(),
            second: second.into(),
            filtered_words: &self.settings.filtered_words,
            account: None,
            guild: None,
        };
        (guild::of(definition).line)(&mut input).unwrap_or_default()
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

pub(in crate::bridge) fn audit(request: &ModerationRequest, reply: &str, color: u32) -> Action {
    let mut embed = audit_embed(
        request.definition.title,
        request.officer,
        &request.command,
        reply,
        color,
    );
    if let Approval::By(approver) = request.approval {
        embed
            .fields
            .push(("Approved by".into(), format!("<@{approver}>")));
    }
    Action::audit(embed)
}

fn officer_label(name: &str) -> String {
    format!("{name} (Discord)")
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
