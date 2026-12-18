use std::collections::HashMap;
use std::num::NonZeroU64;
use std::time::Instant;

use super::approvals::PendingApproval;
use super::guild::{self, GuildInput, LEAVE};
use crate::bridge::commands::{self, Definition, Level, audit_embed};
use crate::bridge::connection::NOT_CONNECTED;
use crate::bridge::embeds::alert;
use crate::bridge::embeds::{RED, YELLOW};
use crate::bridge::officer_actions::{Invitee, Officer, OfficerAction, Reply, Work};
use crate::bridge::{Action, ButtonPress, Core, Kick, MessageRef, ONLINE_LINE, Response, in_game};

// The officer that the guild notification of a guild command names instead of the bridge
// account.
pub(in crate::bridge) struct Credit {
    pub(in crate::bridge) label: String,
    pub(in crate::bridge) kick: Option<Kick>,
}

#[derive(Default)]
pub struct Moderation {
    // Kicks that wait for the officer's confirmation, by the slash command's ID.
    pub(in crate::bridge) confirmations: HashMap<NonZeroU64, (OfficerAction, Instant)>,
    // Requests that wait for a second officer, by the ID of the asking interaction, with
    // their end and their post.
    pub(in crate::bridge) approvals: HashMap<NonZeroU64, Waiting>,
    // Requests from before a restart, which the start ends.
    pub(in crate::bridge) kept_approvals: Vec<PendingApproval>,
}

pub(in crate::bridge) type Waiting = (OfficerAction, Instant, Option<MessageRef>);

impl Moderation {
    pub(in crate::bridge) fn new(kept_approvals: Vec<PendingApproval>) -> Self {
        Self {
            kept_approvals,
            ..Self::default()
        }
    }
}

impl Core {
    pub(in crate::bridge) fn start_moderation(
        &mut self,
        definition: &'static Definition,
        arguments: Vec<String>,
        officer: Officer,
        roles: &[NonZeroU64],
        reply: Reply,
        now: Instant,
    ) -> Vec<Action> {
        let officer_id = officer.id;
        let command = commands::written(definition, &arguments);
        let refuse = |reply: Reply, text: &str| {
            let answer = reply.answer(commands::failure_embed(definition.title, text));
            let audit = audit_embed(definition.title, officer_id, &command, text, RED);
            answer.into_iter().chain([Action::audit(audit)]).collect()
        };
        let guild = guild::of(definition);
        if !self.connections.minecraft() && !guild.offline {
            return refuse(reply, NOT_CONNECTED);
        }
        let mut input = GuildInput {
            player: arguments.first().cloned().unwrap_or_default(),
            second: arguments.get(1).cloned().unwrap_or_default(),
            filtered_words: self.settings.filtered_words(),
            account: self.bridge_account.name(),
            guild: self.bridge_account.guild(),
        };
        let line = match (guild.line)(&mut input) {
            Ok(line) => line,
            Err(problem) => return refuse(reply, problem),
        };
        let (player, second) = (input.player, input.second);
        if line.len() > in_game::LINE_LIMIT {
            return refuse(reply, "The reason is too long.");
        }
        let question = guild.question.map(|question| question(&player, &second));
        let work = match definition.name == guild::INVITE.name {
            true => {
                let rank = match second.is_empty() {
                    true => None,
                    false => match self.invite_rank(&second, &officer, roles) {
                        Ok(rank) => Some(rank),
                        Err(problem) => return refuse(reply, &problem),
                    },
                };
                Work::Invite {
                    line,
                    invitee: Invitee::NotLookedUp,
                    rank,
                }
            }
            false => Work::InGame(line),
        };
        let reason = match definition.name == guild::KICK.name {
            true => second,
            false => String::new(),
        };
        let action = OfficerAction {
            player,
            reason,
            question,
            ..self.asked(definition, &arguments, officer, work)
        };
        if definition.name == LEAVE.name
            && action.player.is_empty()
            && let Reply::New(interaction) = reply
        {
            self.look_up_guild_then_leave(action, interaction.clone());
            return vec![Action::Respond {
                interaction,
                response: Response::Deferred { ephemeral: true },
            }];
        }
        self.pass_gates(action, reply, now)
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

    // The button is on a message that the officers share, so anyone there can press it.
    pub(in crate::bridge) fn accept_pressed(
        &mut self,
        press: ButtonPress,
        player: String,
        now: Instant,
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
        let level = self.level_for(&roles, definition);
        if level < Level::Officer {
            return refuse("Only officers can accept join requests.");
        }
        if !commands::valid_player_name(&player) {
            return vec![];
        }
        if !self.connections.minecraft() {
            return refuse(NOT_CONNECTED);
        }
        let arguments = [player.clone()];
        let work = Work::InGame(format!("g accept {player}"));
        let officer = Officer {
            id: user,
            name: author.display_name,
            level,
        };
        let action = self.asked(definition, &arguments, officer, work);
        // The card is in Discord's layout components, which take no embed, so the officer
        // gets the reply on their own.
        self.pass_gates(action, Reply::New(interaction), now)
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
            filtered_words: self.settings.filtered_words(),
            account: None,
            guild: None,
        };
        (guild::of(definition).line)(&mut input).unwrap_or_default()
    }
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
